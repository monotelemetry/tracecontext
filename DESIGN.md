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

- A missing, repeated or invalid `traceparent` discards the pair. The parser accepts up to 512 bytes after trimming surrounding HTTP whitespace. It preserves opaque extensions on later versions.
- Repeated `tracestate` fields join with commas and retain their order. The parser accepts up to 32 distinct entries and 8192 combined bytes. Duplicate vendor keys, invalid syntax or an oversized field discard only the state.
- `TraceContext::new` formats a version 00 field from an existing trace ID, span ID and flags. Use `TraceContext::traceparent` to forward the received version and extensions unchanged.

## Choosing a destination

The caller decides which requests may supply context and which destinations may receive it. Vendor state can contain sensitive data. Trace identifiers are supplied by the caller and cannot establish identity or authorization.
