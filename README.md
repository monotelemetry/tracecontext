# Trace Context

[![CI](https://github.com/monotelemetry/tracecontext/actions/workflows/ci.yml/badge.svg)](https://github.com/monotelemetry/tracecontext/actions/workflows/ci.yml)

Parse and forward [W3C Trace Context](https://www.w3.org/TR/trace-context/) in Rust. The default build uses only the standard library. A service can pass along a caller's trace ID, parent ID, flags and vendor state without creating a span.

## Getting started

```shell
cargo add tracecontext
```

```rust
use tracecontext::TraceContext;

let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
let context = TraceContext::from_headers(parent, Some("edge=one")).unwrap();

assert_eq!(context.trace_id(), "4bf92f3577b34da6a3ce929d0e0e4736");
assert_eq!(context.traceparent(), parent);
assert_eq!(context.tracestate(), Some("edge=one"));
```

For repeated HTTP fields, pass the raw field values in order to `TraceContext::extract`. The [forwarding example](examples/src/propagation.rs) combines two `tracestate` fields. Run it with `cargo run --example propagation`.

Enable `propagation` to bind a parsed context with `scope.with(trace)`. Use `TraceContext::from_scope(&scope)` to borrow it or `TraceContext::current()` to capture the active context. Transport adapters can use `propagation::receive` and `propagation::inject`. All participants must share one version of `tracecontext` and `scopes`.

See the [design](DESIGN.md) for validation rules and forwarding limits.

## Development

The minimum supported Rust version is 1.91.0. Run `cargo x check` and `cargo x test` for the workspace. Run `cargo x lint` with nightly Rust, rustfmt and Clippy installed. Use `cargo x bench` to measure parsing and forwarding. See the [changelog](CHANGELOG.md) for release history.

## License

Copyright 2026 MonoTelemetry Developers

Licensed under the [Apache License, Version 2.0](LICENSE).
