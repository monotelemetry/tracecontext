# Trace Context

Read [AGENTS.md](https://github.com/monotelemetry/.github/blob/main/AGENTS.md) and [DESIGN.md](https://github.com/monotelemetry/.github/blob/main/DESIGN.md) from `monotelemetry/.github`. Prefer a local checkout of that repository when available.

Read the [crate design](DESIGN.md) for this standalone library's contract. Keep this crate focused on parsing and forwarding W3C Trace Context. Leave span creation and destination selection to callers. Test how an invalid parent and an invalid vendor state affect the two headers independently.

For Rust changes, run `cargo x check`, `cargo x lint` and `cargo x test`. Exercise public behavior in `tests-integration`. Check the published crate with `cargo package --locked --package tracecontext`.
