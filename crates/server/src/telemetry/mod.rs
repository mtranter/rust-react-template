//! Logs to stdout and, when `OTEL_EXPORTER_OTLP_ENDPOINT` is set, traces and
//! metrics over OTLP, configured only by the standard `OTEL_*` variables (`.env.example`).

mod logs;
mod otlp;

use crate::config::Environment;
use logs::levels;
use opentelemetry::global;
use opentelemetry::metrics::MeterProvider;
use opentelemetry::trace::TracerProvider;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::trace::SdkTracerProvider;
use otlp::{Throttled, is_export_path, meter, tracer};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::{Layer, prelude::*};

/// The process's telemetry pipeline. Dropping it shuts the pipeline down,
/// exporting what is buffered; [`Telemetry::flush`] exports it and keeps going,
/// as a host that freezes the process between invocations needs.
#[must_use = "dropping it shuts the trace and metric pipelines down"]
pub struct Telemetry {
    tracer: Option<SdkTracerProvider>,
    meter: Option<SdkMeterProvider>,
}

impl Telemetry {
    /// Exports every finished span still buffered, and the metrics as they
    /// stand, blocking until they are sent.
    pub fn flush(&self) {
        if let Some(tracer) = &self.tracer
            && let Err(err) = tracer.force_flush()
        {
            tracing::warn!(error = %err, "flushing spans failed");
        }
        if let Some(meter) = &self.meter
            && let Err(err) = meter.force_flush()
        {
            tracing::warn!(error = %err, "flushing metrics failed");
        }
    }

    /// Exports what is buffered and stops exporting. Dropping it does the same.
    pub fn shutdown(mut self) {
        self.shut_down();
    }

    fn shut_down(&mut self) {
        if let Some(tracer) = self.tracer.take()
            && let Err(err) = tracer.shutdown()
        {
            tracing::warn!(error = %err, "shutting the trace pipeline down failed");
        }
        if let Some(meter) = self.meter.take()
            && let Err(err) = meter.shutdown()
        {
            tracing::warn!(error = %err, "shutting the metric pipeline down failed");
        }
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        self.shut_down();
    }
}

/// `service` names the binary, `OTEL_SERVICE_NAME`'s default. A second call
/// installs nothing (`try_init`) and exports nothing. Call it before building
/// the pool and the app: their instruments record into the meter provider
/// installed when they are built.
pub fn init(env: Environment, service: &'static str) -> Telemetry {
    let (tracer, meter, problem) = match tracer(service).and_then(|tracer| {
        let meter = meter(service)?;
        Ok((tracer, meter))
    }) {
        Ok((tracer, meter)) => (tracer, meter, None),
        Err(problem) => (None, None, Some(problem)),
    };
    // Each layer filters by `RUST_LOG` on its own, not the registry, so that
    // sqlx's query events reach `QuerySpans` at `DEBUG` without being logged.
    let traces = tracer.as_ref().map(|provider| {
        tracing_opentelemetry::layer()
            .with_tracer(provider.tracer(service))
            .with_filter(levels())
            .with_filter(filter_fn(|meta| !is_export_path(meta)))
    });
    let queries = tracer
        .as_ref()
        .map(|provider| app_web::QuerySpans::layer(provider.tracer(service)));
    // Only with export on: sqlx then builds an event for each acquire.
    let pool_waits = meter
        .as_ref()
        .map(|provider| app_web::PoolWaits::layer(&provider.meter("app-web")));
    let registry = tracing_subscriber::registry()
        .with(Throttled::default())
        .with(traces)
        .with(queries)
        .with(pool_waits);

    let installed = registry.with(logs::layer(env)).try_init();
    if let Some(problem) = problem {
        tracing::warn!(error = %problem, "exporting no traces or metrics");
    }
    if installed.is_err() {
        return Telemetry {
            tracer: None,
            meter: None,
        };
    }
    if let Some(meter) = &meter {
        global::set_meter_provider(meter.clone());
    }
    Telemetry { tracer, meter }
}

#[cfg(test)]
mod tests {
    use super::otlp::Throttled;
    use std::time::{Duration, Instant};

    #[test]
    fn a_warning_repeats_only_after_a_minute() {
        let throttled = Throttled::default();
        let start = Instant::now();
        assert!(throttled.allows("ExportError", start));
        assert!(!throttled.allows("ExportError", start + Duration::from_secs(59)));
        assert!(throttled.allows("SpanDroppingStarted", start + Duration::from_secs(59)));
        assert!(throttled.allows("ExportError", start + Duration::from_secs(60)));
    }
}
