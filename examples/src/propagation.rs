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
use tracecontext::TRACEPARENT;
use tracecontext::TRACESTATE;
use tracecontext::TraceContext;

fn main() {
    let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let states = ["edge=1".as_bytes(), "cache=2".as_bytes()];
    let Some(context) = TraceContext::extract([parent.as_bytes()], states) else {
        return;
    };
    println!("{TRACEPARENT}: {}", context.traceparent());
    if let Some(state) = context.tracestate() {
        println!("{TRACESTATE}: {state}");
    }
}
