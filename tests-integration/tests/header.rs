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
use tracecontext::TraceContext;

const PARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

#[test]
fn preserves_incoming_id_and_flags_without_starting_a_span() {
    let context = TraceContext::from_headers(&format!(" \t{PARENT}\t "), None).unwrap();
    assert_eq!(context.trace_id(), "4bf92f3577b34da6a3ce929d0e0e4736");
    assert_eq!(context.span_id(), "00f067aa0ba902b7");
    assert_eq!(context.flags(), 1);
    assert!(context.is_sampled());
    assert_eq!(context.traceparent(), PARENT);
    assert_eq!(context.tracestate(), None);

    assert!(!context.is_random());
    let parent = TraceContext::new(context.trace_id(), context.span_id(), 0xfe).unwrap();
    assert_eq!(parent.traceparent(), format!("{}fe", &PARENT[..53]));
    assert_eq!(parent.flags(), 0xfe);
    assert!(!parent.is_sampled());
    assert!(parent.is_random());
    assert_eq!(
        TraceContext::from_headers(parent.traceparent(), None),
        Some(parent.clone())
    );
    assert!(TraceContext::new(context.trace_id(), "0000000000000000", 0).is_none());
    assert!(TraceContext::new("bad", parent.span_id(), 0).is_none());
}

#[test]
fn forwards_independent_flags_and_preserves_unknown_bits() {
    for (flags, sampled, random) in [
        (0x00, false, false),
        (0x01, true, false),
        (0x02, false, true),
        (0x83, true, true),
    ] {
        let header = format!("{}{:02x}", &PARENT[..53], flags);
        let context = TraceContext::extract([header.as_bytes()], []).unwrap();
        assert_eq!(context.is_sampled(), sampled);
        assert_eq!(context.is_random(), random);
        assert_eq!(context.flags(), flags);
        assert_eq!(context.traceparent(), header);
    }
}

#[test]
fn rejects_malformed_parents_and_discards_their_state() {
    for invalid in [
        "",
        "00-00000000000000000000000000000000-00f067aa0ba902b7-01",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-0000000000000000-01",
        "ff-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01-extra",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-1",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-1A",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01\r\n",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01,",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00F067aa0ba902b7-01",
        "00-4bf92F3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
        "00-4bf92f3577b34da6a3ce929d0e0e473-00f067aa0ba902b7-01",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b-01",
    ] {
        assert!(TraceContext::from_headers(invalid, Some("ok=1")).is_none());
    }
}

#[test]
fn forwards_future_version_and_opaque_extensions() {
    let future = format!("01-{}-extension-suffix", &PARENT[3..]);
    let state = "a=one, ,1@vendor=two";
    let context = TraceContext::from_headers(&future, Some(state)).unwrap();
    assert_eq!(context.traceparent(), future);
    assert_eq!(context.tracestate(), Some(state));
    let current =
        TraceContext::new(context.trace_id(), context.span_id(), context.flags()).unwrap();
    assert_eq!(current.traceparent(), PARENT);

    let long = format!("01-{}-{}", &PARENT[3..], "x".repeat(456));
    assert_eq!(long.len(), 512);
    assert_eq!(
        TraceContext::from_headers(&long, None)
            .unwrap()
            .traceparent(),
        long
    );
    assert!(TraceContext::from_headers(&format!("{long}x"), None).is_none());
}

#[test]
fn combines_ordered_state_only_for_a_single_parent() {
    let states = ["a=one".as_bytes(), "b=two".as_bytes()];
    let context = TraceContext::extract([PARENT.as_bytes()], states).unwrap();
    assert_eq!(context.tracestate(), Some("a=one,b=two"));
    assert_eq!(
        context,
        TraceContext::from_headers(PARENT, Some("a=one,b=two")).unwrap()
    );
    for parents in [
        vec![],
        vec![PARENT.as_bytes(), PARENT.as_bytes()],
        vec![b"\xff"],
    ] {
        assert!(TraceContext::extract(parents, states).is_none());
    }
    for invalid in [b"\xff".as_slice(), b"a=duplicate", b"missing"] {
        let context = TraceContext::extract([PARENT.as_bytes()], [states[0], invalid]).unwrap();
        assert_eq!(context.traceparent(), PARENT);
        assert_eq!(context.tracestate(), None);
    }
}

#[test]
fn rejects_invalid_vendor_data_independently_of_the_parent() {
    for invalid in [
        "",
        ", \t,",
        "upper=1,Upper=2",
        "k=v,k=x",
        "k=bad\r\n",
        "no-value",
        "a =one",
        "1=bad",
        "a@=x",
        "a@1=x",
        "a@b@c=x",
        "@a=x",
        "a=b=c",
        "a=\t",
        "a=é",
        "a=\u{7f}",
        &format!("{}=x", "a".repeat(257)),
        &format!("a={}", "x".repeat(257)),
        &format!("{}@a=x", "a".repeat(242)),
        &format!("a@{}=x", "a".repeat(15)),
    ] {
        let context = TraceContext::from_headers(PARENT, Some(invalid)).unwrap();
        assert_eq!(context.traceparent(), PARENT);
        assert_eq!(context.tracestate(), None, "{invalid:?}");
    }
}

#[test]
fn preserves_full_vendor_state_within_member_and_byte_limits() {
    let state = (0..32)
        .map(|i| format!(",k{i}={}", "x".repeat(20)))
        .collect::<String>();
    assert!(state.len() > 512);
    let context = TraceContext::from_headers(PARENT, Some(&state)).unwrap();
    assert_eq!(context.tracestate(), Some(state.as_str()));
    let extra = TraceContext::extract([PARENT.as_bytes()], [state.as_bytes(), b"extra=1"]).unwrap();
    assert_eq!(extra.tracestate(), None);

    let first = format!("a=x{}", " ".repeat(8185));
    for (last, fits) in [("b=y", true), ("b=yy", false)] {
        let fields = [first.as_bytes(), last.as_bytes()];
        let context = TraceContext::extract([PARENT.as_bytes()], fields).unwrap();
        assert_eq!(context.tracestate().is_some(), fits);
    }
}
