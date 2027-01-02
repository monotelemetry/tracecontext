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
fn explicit_state_is_checked_and_can_be_replaced_or_cleared() {
    let trace = TraceContext::new(&PARENT[3..35], &PARENT[36..52], 1)
        .unwrap()
        .with_tracestate("edge=one,cache=two")
        .unwrap();
    assert_eq!(trace.traceparent(), PARENT);
    assert_eq!(trace.tracestate(), Some("edge=one,cache=two"));
    let next = trace.with_span_id("b7ad6b7169203331").unwrap();
    let updated = next.with_tracestate("cache=three,edge=one").unwrap();
    assert_eq!(updated.span_id(), "b7ad6b7169203331");
    assert!(updated.with_tracestate("edge=one,edge=two").is_none());
    assert!(updated.with_tracestate(Some("")).is_none());
    assert_eq!(updated.with_tracestate(None).unwrap().tracestate(), None);
    assert_eq!(updated.tracestate(), Some("cache=three,edge=one"));
    assert_eq!(next.tracestate(), trace.tracestate());
}

#[test]
fn deriving_an_outgoing_parent_preserves_state_and_only_known_flags() {
    for flags in 0..=u8::MAX {
        let raw = format!("{}{flags:02x}", &PARENT[..53]);
        let parent = TraceContext::from_headers(&raw, Some("edge=one,cache=two")).unwrap();
        assert_eq!(parent.flags(), flags);
        let built = TraceContext::new(parent.trace_id(), parent.span_id(), flags).unwrap();
        assert_eq!(built.traceparent(), raw);
        let child = parent.with_span_id("b7ad6b7169203331").unwrap();
        assert_eq!(
            child.traceparent(),
            format!(
                "00-{}-b7ad6b7169203331-{:02x}",
                parent.trace_id(),
                flags & 3
            )
        );
        assert_eq!(child.is_sampled(), parent.is_sampled());
        assert_eq!(child.is_random(), parent.is_random());
        assert_eq!(child.tracestate(), parent.tracestate());
        assert_eq!(parent.traceparent(), raw);
    }
    let parent = TraceContext::from_headers(PARENT, None).unwrap();
    for invalid in [
        "0000000000000000",
        "0123",
        "B7AD6B7169203331",
        "0123456789abcdeg",
    ] {
        assert!(parent.with_span_id(invalid).is_none());
    }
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
        "00_4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
        "00-4bf92f3577b34da6a3ce929d0e0e4736_00f067aa0ba902b7-01",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7_01",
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
fn rejects_unsupported_versions_with_or_without_extensions() {
    for raw in [
        format!("01{}", &PARENT[2..]),
        format!("01{}-extra", &PARENT[2..]),
    ] {
        assert!(TraceContext::from_headers(&raw, Some("edge=one")).is_none());
        assert!(TraceContext::extract([raw.as_bytes()], [b"edge=one".as_slice()]).is_none());
    }
}

#[test]
fn repeated_span_changes_preserve_the_trace_and_leave_the_original_header_intact() {
    let raw = format!("{}83", &PARENT[..53]);
    let parent = TraceContext::from_headers(&raw, Some("edge=one")).unwrap();
    let mut current = parent.clone();
    for id in ["0123456789abcdef", "0000000000000001", "ffffffffffffffff"] {
        current = current.with_span_id(id).unwrap();
        assert_eq!(current.span_id(), id);
        assert_eq!(current.trace_id(), parent.trace_id());
        assert_eq!(current.tracestate(), Some("edge=one"));
        assert_eq!(
            current.traceparent(),
            format!("00-{}-{id}-03", parent.trace_id())
        );
        assert_eq!(
            TraceContext::from_headers(current.traceparent(), current.tracestate()).as_ref(),
            Some(&current)
        );
    }
    assert_eq!(parent.traceparent(), raw);
}

#[test]
fn combines_ordered_state_only_for_a_single_parent() {
    let states = ["a=one".as_bytes(), " ,1@vendor=two".as_bytes()];
    let context = TraceContext::extract([PARENT.as_bytes()], states).unwrap();
    assert_eq!(context.tracestate(), Some("a=one, ,1@vendor=two"));
    assert_eq!(
        context,
        TraceContext::from_headers(PARENT, Some("a=one, ,1@vendor=two")).unwrap()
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
        assert!(context.with_tracestate(invalid).is_none());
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
