// Copyright 2026 MonoTelemetry Developers
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::hint::black_box;
use std::time::Instant;

use tracecontext::TraceContext;
use tracecontext::TraceParent;

const PARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

fn main() {
    measure("parse-parent", 500_000, || {
        black_box(black_box(PARENT).parse::<TraceParent>().unwrap());
    });
    measure("parse-pair", 300_000, || {
        let state = black_box("edge=one,cache=two");
        black_box(TraceContext::from_headers(black_box(PARENT), Some(state)).unwrap());
    });
    measure("forward", 300_000, || {
        let states = black_box(["edge=one".as_bytes(), "cache=two".as_bytes()]);
        let context = TraceContext::extract([black_box(PARENT.as_bytes())], states).unwrap();
        black_box((context.traceparent(), context.tracestate()));
    });
}
fn measure(name: &str, requests: usize, run: impl Fn()) {
    let start = Instant::now();
    for _ in 0..requests {
        run();
    }
    println!(
        "{name} {requests} requests in {} ms",
        start.elapsed().as_millis()
    );
}
