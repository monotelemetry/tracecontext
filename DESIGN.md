# Forwarding Trace Context

A service that passes through a [W3C Trace Context](https://www.w3.org/TR/trace-context/) keeps the incoming parent ID and flags. If a tracer creates a span, let it produce the outgoing headers. When either outgoing field is already present, leave both fields alone to avoid pairing a parent with unrelated vendor state.

## Reading a request

Use `TraceContext::from_headers` for a single parent and optional vendor state. For HTTP requests, pass all values of `TRACEPARENT` and `TRACESTATE` to `TraceContext::extract` in received order.

```rust
use tracecontext::TraceContext;

let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
let states = ["edge=one".as_bytes(), "cache=two".as_bytes()];
let context = TraceContext::extract([parent.as_bytes()], states).unwrap();

assert_eq!(context.span_id(), "00f067aa0ba902b7");
assert!(context.is_sampled());
assert!(!context.is_random());
assert_eq!(context.tracestate(), Some("edge=one,cache=two"));
```

- The parser accepts only a 55-byte version `00` `traceparent` after trimming surrounding spaces and tabs. A missing, repeated or invalid `traceparent` discards the pair.
- Repeated `tracestate` fields join with commas and retain their order. The parser accepts up to 32 distinct entries and 8192 combined bytes. Duplicate vendor keys, invalid syntax or an oversized field discard only the state.
- `TraceContext::new` formats a version `00` field from an existing trace ID, span ID and flags. Use `TraceContext::traceparent` to forward the field unchanged.

## Scoped forwarding

Enable the `scopes` feature to bind a parsed trace context to a scope. The [propagation crate](https://github.com/monotelemetry/propagation) handles request boundaries. Its `Protocols::receive` clears the inherited trace for a missing or invalid parent. `Protocols::inject` forwards the pair only when both outgoing headers are absent.

For a synchronous block, keep the guard returned by `scopes::Scope::bind(context)` and drop it before awaiting. For async work, import `scopes::ScopedExt` and use `work().bind(context).await`. Each poll inherits the caller's other bindings.

To store a parsed context in a snapshot, use `let request = scope.with(context);`. Use `TraceContext::from_scope(&request)` to borrow it or `TraceContext::current()` to capture the active context. Both return `None` when the binding is absent. Reading `context.trace_id()` creates no span.

## Choosing a destination

The caller decides which requests may supply context and which destinations may receive it. Vendor state can contain sensitive data. Trace identifiers are supplied by the caller and cannot establish identity or authorization.
