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
use tracecontext::propagation::inject;
use tracecontext::propagation::receive;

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
    let trace = TraceContext::from_scope(&scope).unwrap();
    assert_eq!(trace.trace_id(), &parent[3..35]);
    assert_eq!(trace.flags(), 3);
    assert_eq!(trace.tracestate(), Some("edge=one"));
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
    assert_eq!(TraceContext::from_scope(&next), None);
    assert!(inject(&next, |_| None).is_empty());
}

#[test]
fn invalid_parent_clears_the_nested_binding_and_drop_restores_it() {
    let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let trace = TraceContext::from_headers(parent, Some("edge=one")).unwrap();
    let outer = Scope::new().with(trace);
    let _outer = outer.enter();
    let saved = TraceContext::current().unwrap();
    {
        let nested = receive(&outer, |_| [b"invalid".as_slice()]);
        let _nested = nested.enter();
        assert_eq!(TraceContext::current(), None);
        assert_eq!(TraceContext::from_scope(&outer), Some(&saved));
    }
    assert_eq!(TraceContext::current(), Some(saved));
}

#[test]
fn a_bound_span_forwards_its_own_id_until_the_guard_drops() {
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
        let headers = inject(&scope, |_| None);
        assert_eq!(
            headers[0].1,
            "00-4bf92f3577b34da6a3ce929d0e0e4736-b7ad6b7169203331-03"
        );
        assert_eq!(headers[1].1, "edge=one");
    }
    let detached = Scope::current().with(TraceContext::UNSET);
    assert!(inject(&detached, |_| None).is_empty());
    assert_eq!(detached.get(&REQUEST), Some(&42));
    assert_eq!(TraceContext::current().unwrap().traceparent(), incoming);
}
