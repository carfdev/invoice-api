use std::time::Duration;
use axum::{body::Body, http::{Request, Response}};
use tower_http::{
    classify::{ServerErrorsAsFailures, SharedClassifier},
    trace::{DefaultOnBodyChunk, DefaultOnEos, DefaultOnFailure, TraceLayer},
};
use tracing::Span;

type RequestTrace = TraceLayer<
    SharedClassifier<ServerErrorsAsFailures>,
    fn(&Request<Body>) -> Span,
    fn(&Request<Body>, &Span),
    fn(&Response<Body>, Duration, &Span),
    DefaultOnBodyChunk,
    DefaultOnEos,
    DefaultOnFailure,
>;

pub fn request_trace_layer() -> RequestTrace {
    TraceLayer::new_for_http()
        .make_span_with(make_request_span as fn(&Request<Body>) -> Span)
        .on_request(on_request as fn(&Request<Body>, &Span))
        .on_response(on_response as fn(&Response<Body>, Duration, &Span))
}

fn make_request_span(request: &axum::http::Request<axum::body::Body>) -> Span {
    tracing::info_span!(
        "request",
        method = %request.method(),
        uri = %request.uri(),
    )
}

fn on_request(request: &axum::http::Request<axum::body::Body>, _span: &Span) {
    tracing::info!("--> {} {}", request.method(), request.uri());
}

fn on_response(response: &axum::http::Response<axum::body::Body>, latency: Duration, _span: &Span) {
    tracing::info!("<-- {} ({}ms)", response.status(), latency.as_millis());
}
