# Changelog

## v0.0.1 (2026-12-27)

- Parse and validate W3C `traceparent` with `TraceParent` and preserve extensions from future versions.
- Use `TraceContext::extract` to combine repeated `tracestate` headers and forward a valid parent even when the state is invalid.
