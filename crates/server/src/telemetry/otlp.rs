//! The OTLP trace and metric exporters, configured only by the standard `OTEL_*` variables.

use crate::{API_VERSION, APP_NAME};
use async_trait::async_trait;
use opentelemetry::{KeyValue, Value};
use opentelemetry_http::{Bytes, HttpClient, HttpError};
use opentelemetry_otlp::{
    MetricExporter, Protocol, SpanExporter, WithExportConfig, WithHttpConfig,
};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::trace::SdkTracerProvider;
use poem::http::{Request, Response};
use std::collections::HashMap;
use std::env;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

/// The OTLP HTTP client's own timeout: the exporter's default (`OTEL_EXPORTER_OTLP_TIMEOUT`).
const EXPORT_TIMEOUT: Duration = Duration::from_secs(10);
const WARN_AT_MOST_EVERY: Duration = Duration::from_secs(60);

fn exporting() -> bool {
    env::var("OTEL_EXPORTER_OTLP_ENDPOINT").is_ok_and(|endpoint| !endpoint.trim().is_empty())
}

/// `None` when `OTEL_EXPORTER_OTLP_ENDPOINT` is unset.
pub(super) fn tracer(service: &'static str) -> Result<Option<SdkTracerProvider>, String> {
    if !exporting() {
        return Ok(None);
    }
    let exporter = SpanExporter::builder()
        .with_http()
        .with_protocol(protocol()?)
        .with_http_client(Blocking::new()?)
        .build()
        .map_err(|err| err.to_string())?;
    // The batch processor exports from a thread of its own, so a slow or
    // unreachable collector fills its queue, and drops spans, rather than
    // holding up a request. The sampler is read from `OTEL_TRACES_SAMPLER`.
    Ok(Some(
        SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .with_resource(resource(service))
            .build(),
    ))
}

/// `None` when `OTEL_EXPORTER_OTLP_ENDPOINT` is unset.
pub(super) fn meter(service: &'static str) -> Result<Option<SdkMeterProvider>, String> {
    if !exporting() {
        return Ok(None);
    }
    let exporter = MetricExporter::builder()
        .with_http()
        .with_protocol(protocol()?)
        .with_http_client(Blocking::new()?)
        .build()
        .map_err(|err| err.to_string())?;
    // A request only adds to aggregates in memory; the periodic reader
    // collects and exports them from a thread of its own, every
    // `OTEL_METRIC_EXPORT_INTERVAL` (60 s by default).
    Ok(Some(
        SdkMeterProvider::builder()
            .with_periodic_exporter(exporter)
            .with_resource(resource(service))
            .build(),
    ))
}

/// `OTEL_EXPORTER_OTLP_PROTOCOL`, `http/protobuf` by default. gRPC isn't built
/// in: it would bring tonic and its TLS stack into the one binary for a choice
/// every collector also serves over HTTP.
fn protocol() -> Result<Protocol, String> {
    match env::var("OTEL_EXPORTER_OTLP_PROTOCOL")
        .as_deref()
        .map(str::trim)
    {
        Err(_) | Ok("") | Ok("http/protobuf") => Ok(Protocol::HttpBinary),
        Ok("http/json") => Ok(Protocol::HttpJson),
        Ok(other) => Err(format!(
            "OTEL_EXPORTER_OTLP_PROTOCOL={other} isn't supported: use http/protobuf or http/json"
        )),
    }
}

/// From `OTEL_SERVICE_NAME` and `OTEL_RESOURCE_ATTRIBUTES` (read by the
/// SDK's detectors), else `service`; with the app's name and version.
fn resource(service: &'static str) -> Resource {
    let detected = Resource::builder().build();
    let named = detected
        .get(&"service.name".into())
        .is_some_and(|name| !name.as_str().starts_with("unknown_service"));
    let builder = Resource::builder().with_attributes([
        KeyValue::new("service.namespace", APP_NAME),
        KeyValue::new("service.version", API_VERSION),
    ]);
    if named {
        builder.build()
    } else {
        builder.with_service_name(Value::from(service)).build()
    }
}

/// The spans and events the exporter's own HTTP calls make, which would
/// otherwise each become a span to export.
pub(super) fn is_export_path(meta: &Metadata<'_>) -> bool {
    ["opentelemetry", "hyper", "h2", "reqwest"]
        .iter()
        .any(|prefix| meta.target().starts_with(prefix))
}

/// The OTLP client: reqwest 0.12, the workspace's, without its own runtime.
/// The batch processor's thread blocks on it. opentelemetry-otlp's own
/// reqwest feature would bring reqwest 0.13 and its aws-lc-rs (ADR 0005).
#[derive(Debug)]
struct Blocking(reqwest::blocking::Client);

impl Blocking {
    fn new() -> Result<Self, String> {
        // A blocking client may not be built inside an async runtime.
        std::thread::spawn(|| {
            reqwest::blocking::Client::builder()
                .timeout(EXPORT_TIMEOUT)
                .build()
        })
        .join()
        .map_err(|_| "building the OTLP HTTP client panicked".to_string())?
        .map(Self)
        .map_err(|err| err.to_string())
    }
}

#[async_trait]
impl HttpClient for Blocking {
    async fn send_bytes(&self, request: Request<Bytes>) -> Result<Response<Bytes>, HttpError> {
        let (parts, body) = request.into_parts();
        let sent = self
            .0
            .request(parts.method, parts.uri.to_string())
            .headers(parts.headers)
            .body(body.to_vec())
            .send()?;
        let mut response = Response::builder().status(sent.status());
        if let Some(headers) = response.headers_mut() {
            *headers = sent.headers().clone();
        }
        Ok(response.body(sent.bytes()?)?)
    }
}

/// Lets each of the OpenTelemetry SDK's own warnings and errors (a span
/// dropped from a full queue, a failed export) through at most once a minute.
#[derive(Default)]
pub(super) struct Throttled {
    last: Mutex<HashMap<&'static str, Instant>>,
}

impl Throttled {
    pub(super) fn allows(&self, name: &'static str, now: Instant) -> bool {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match last.get(name) {
            Some(at) if now.duration_since(*at) < WARN_AT_MOST_EVERY => false,
            _ => {
                last.insert(name, now);
                true
            }
        }
    }
}

impl<S: Subscriber> Layer<S> for Throttled {
    fn event_enabled(&self, event: &Event<'_>, _: Context<'_, S>) -> bool {
        let meta = event.metadata();
        !meta.target().starts_with("opentelemetry") || self.allows(meta.name(), Instant::now())
    }
}
