# Changelog

## v0.1.0 (2027-01-02)

- Use `TraceContext` directly in place of `TraceParent`. Parsing accepts only 55-byte version 00 parents. Read a single parent and optional state with `from_headers` or pass repeated header values to `extract`.
- Construct a version 00 parent from IDs and flags, inspect the sampled and random flags, and use `with_span_id` to replace the span ID.
- Enable the optional `scopes` feature to bind a trace, read it with `current` or `from_scope`, and clear an inherited trace with `TraceContext::UNSET`.

## v0.0.1 (2026-12-27)

- Parse and validate W3C `traceparent` with `TraceParent` and preserve extensions from future versions.
- Use `TraceContext::extract` to combine repeated `tracestate` headers and forward a valid parent even when the state is invalid.
