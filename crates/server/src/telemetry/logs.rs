//! The stdout log format: JSON in prod, pretty elsewhere, each line carrying its trace ids.

use crate::config::Environment;
use opentelemetry::trace::TraceContextExt;
use std::fmt as std_fmt;
use tracing::{Event, Subscriber};
use tracing_subscriber::fmt::FmtContext;
use tracing_subscriber::fmt::format::{FormatEvent, FormatFields, Writer};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{EnvFilter, Layer, fmt};

pub(super) fn levels() -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"))
}

/// Stdout's layer for `env`.
pub(super) fn layer<S>(env: Environment) -> Box<dyn Layer<S> + Send + Sync>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    match env {
        Environment::Prod => fmt::layer()
            .json()
            .with_current_span(true)
            .map_event_format(WithTraceIds::json)
            .with_filter(levels())
            .boxed(),
        Environment::Dev | Environment::Test => fmt::layer()
            .pretty()
            .map_event_format(WithTraceIds::pretty)
            .with_filter(levels())
            .boxed(),
    }
}

/// Adds the current span's `trace_id` and `span_id` to a log line, when
/// there is one: as fields of the JSON object, or a last line in the pretty format.
struct WithTraceIds<F> {
    inner: F,
    json: bool,
}

impl<F> WithTraceIds<F> {
    fn json(inner: F) -> Self {
        Self { inner, json: true }
    }

    fn pretty(inner: F) -> Self {
        Self { inner, json: false }
    }
}

impl<S, N, F> FormatEvent<S, N> for WithTraceIds<F>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
    F: FormatEvent<S, N>,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> std_fmt::Result {
        // tracing-opentelemetry makes an entered span's context current.
        let context = opentelemetry::Context::current();
        let span = context.span();
        let ids = span.span_context();
        if !ids.is_valid() {
            return self.inner.format_event(ctx, writer, event);
        }
        let (trace_id, span_id) = (ids.trace_id(), ids.span_id());
        if self.json {
            let mut line = String::new();
            self.inner
                .format_event(ctx, Writer::new(&mut line), event)?;
            let fields = format!(r#"{{"trace_id":"{trace_id}","span_id":"{span_id}","#);
            match line.strip_prefix('{') {
                Some(rest) => write!(writer, "{fields}{rest}"),
                None => writer.write_str(&line),
            }
        } else {
            self.inner.format_event(ctx, writer.by_ref(), event)?;
            writeln!(writer, "    trace_id: {trace_id}, span_id: {span_id}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentelemetry::trace::TracerProvider;
    use opentelemetry_sdk::trace::SdkTracerProvider;
    use std::sync::{Arc, Mutex};
    use tracing_subscriber::prelude::*;

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What one event logs, in a span and out of one, with tracing on.
    fn logged(json: bool) -> (String, String, String) {
        let provider = SdkTracerProvider::builder().build();
        let captured = Captured::default();
        let writer = {
            let captured = captured.clone();
            move || captured.clone()
        };
        let traces = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
        let subscriber = tracing_subscriber::registry().with(traces);
        let ids = if json {
            let subscriber = subscriber.with(
                fmt::layer()
                    .json()
                    .with_writer(writer)
                    .map_event_format(WithTraceIds::json),
            );
            tracing::subscriber::with_default(subscriber, log_in_and_out_of_a_span)
        } else {
            let subscriber = subscriber.with(
                fmt::layer()
                    .pretty()
                    .with_ansi(false)
                    .with_writer(writer)
                    .map_event_format(WithTraceIds::pretty),
            );
            tracing::subscriber::with_default(subscriber, log_in_and_out_of_a_span)
        };
        let lines = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
        (lines, ids.0, ids.1)
    }

    fn log_in_and_out_of_a_span() -> (String, String) {
        tracing::info!("outside");
        let span = tracing::info_span!("work");
        let _entered = span.enter();
        tracing::info!("inside");
        let context = opentelemetry::Context::current();
        let ids = context.span().span_context().clone();
        (ids.trace_id().to_string(), ids.span_id().to_string())
    }

    #[test]
    fn a_json_line_in_a_span_carries_its_trace_and_span_ids() {
        let (lines, trace_id, span_id) = logged(true);
        let lines: Vec<serde_json::Value> = lines
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect();
        assert_eq!(lines[0].get("trace_id"), None);
        assert_eq!(lines[1]["trace_id"], trace_id.as_str());
        assert_eq!(lines[1]["span_id"], span_id.as_str());
        assert_eq!(lines[1]["fields"]["message"], "inside");
    }

    #[test]
    fn a_pretty_line_in_a_span_carries_its_trace_and_span_ids() {
        let (lines, trace_id, span_id) = logged(false);
        let (outside, inside) = lines.split_once("inside").expect("both events are logged");
        assert!(!outside.contains("trace_id"));
        assert!(inside.contains(&format!("trace_id: {trace_id}, span_id: {span_id}")));
    }
}
