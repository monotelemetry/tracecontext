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

use scopes::Scope;
use tracecontext::propagation::inject;
use tracecontext::propagation::receive;
use tracecontext::propagation::trace_id;

#[test]
fn receive_and_forward_as_a_pair() {
    let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-03";
    let scope = receive(&Scope::new(), |name| {
        [if name == "traceparent" {
            parent.as_bytes()
        } else {
            b"edge=one"
        }]
    });
    assert_eq!(trace_id(&scope), Some(&parent[3..35]));
    let headers = inject(&scope, |_| None);
    assert_eq!(headers[0].1, parent);
    assert_eq!(headers[1].1, "edge=one");
    for key in ["traceparent", "tracestate"] {
        assert!(
            inject(&scope, |name| (name == key)
                .then_some(b"existing".as_slice()))
            .is_empty()
        );
    }
    let next = receive(&scope, |_| None);
    assert_eq!(trace_id(&next), None);
    assert!(inject(&next, |_| None).is_empty());
}
