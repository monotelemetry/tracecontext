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

use scopes::Key;
use scopes::Scope;
use tracecontext::TraceContext;

#[test]
fn binding_a_child_preserves_other_keys_and_restores_the_parent() {
    static REQUEST: Key<u32> = Key::new();
    let _request = Scope::bind(REQUEST.value(42));
    let incoming = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-03";
    let _parent = Scope::bind(TraceContext::from_headers(incoming, Some("edge=one")).unwrap());
    {
        let _child = Scope::bind(
            TraceContext::current()
                .unwrap()
                .with_span_id("b7ad6b7169203331")
                .unwrap(),
        );
        let scope = Scope::current();
        assert_eq!(scope.get(&REQUEST), Some(&42));
        let trace = TraceContext::from_scope(&scope).unwrap();
        assert_eq!(
            trace.traceparent(),
            "00-4bf92f3577b34da6a3ce929d0e0e4736-b7ad6b7169203331-03"
        );
        assert_eq!(trace.tracestate(), Some("edge=one"));
    }
    let detached = Scope::current().with(TraceContext::UNSET);
    assert_eq!(TraceContext::from_scope(&detached), None);
    assert_eq!(detached.get(&REQUEST), Some(&42));
    assert_eq!(TraceContext::current().unwrap().traceparent(), incoming);
}
