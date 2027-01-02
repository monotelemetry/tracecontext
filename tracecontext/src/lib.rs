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

#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../DESIGN.md")]
#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

#[cfg(feature = "scopes")]
mod scopes;

/// Header name for the incoming parent and trace flags.
pub const TRACEPARENT: &str = "traceparent";
/// Header name for vendor-specific trace state.
pub const TRACESTATE: &str = "tracestate";

const SAMPLED: u8 = 0x01;
const RANDOM: u8 = 0x02;
const TRACE_ID: Range<usize> = 3..35;
const SPAN_ID: Range<usize> = 36..52;

/// A valid parent and optional vendor state for forwarding to another service.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TraceContext {
    traceparent: [u8; 55],
    tracestate: Option<Arc<str>>,
}

impl fmt::Debug for TraceContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceContext")
            .field("parent", &self.traceparent())
            .field("flags", &self.flags())
            .field("state", &self.tracestate)
            .finish()
    }
}

impl TraceContext {
    /// Builds a version 00 parent with all eight flag bits, including unrecognized bits.
    /// Returns `None` unless both IDs are nonzero lowercase hexadecimal strings of 32 and
    /// 16 digits respectively.
    pub fn new(trace_id: &str, span_id: &str, flags: u8) -> Option<Self> {
        let trace_id = trace_id.as_bytes();
        let span_id = span_id.as_bytes();
        if trace_id.len() != TRACE_ID.len()
            || span_id.len() != SPAN_ID.len()
            || !is_valid_id(trace_id)
            || !is_valid_id(span_id)
        {
            return None;
        }
        Some(Self {
            traceparent: encode_parent(trace_id, span_id, flags),
            tracestate: None,
        })
    }

    /// Replaces the vendor state without changing the parent. Pass `None` to clear the state.
    /// An empty string or invalid state makes this method return `None`.
    pub fn with_tracestate<'a>(&self, state: impl Into<Option<&'a str>>) -> Option<Self> {
        let tracestate = match state.into() {
            Some(raw) => Some(parse_state(raw)?),
            None => None,
        };
        Some(Self {
            traceparent: self.traceparent,
            tracestate,
        })
    }

    /// Replaces the span ID and keeps the trace ID and vendor state. Preserves the sampled
    /// and random flags and clears all other flag bits.
    /// Returns `None` unless the ID is 16 lowercase hexadecimal digits and nonzero.
    #[inline]
    pub fn with_span_id(&self, span_id: &str) -> Option<Self> {
        let span_id = span_id.as_bytes();
        if span_id.len() != SPAN_ID.len() || !is_valid_id(span_id) {
            return None;
        }
        let flags = self.flags() & (SAMPLED | RANDOM);
        Some(Self {
            traceparent: encode_parent(&self.traceparent[TRACE_ID], span_id, flags),
            tracestate: self.tracestate.clone(),
        })
    }

    /// Parses one parent and optional state. An invalid parent returns `None`.
    /// Invalid state is discarded without losing the parent.
    pub fn from_headers(parent: &str, state: Option<&str>) -> Option<Self> {
        Some(Self {
            traceparent: parse_parent(parent)?,
            tracestate: state.and_then(parse_state),
        })
    }

    /// Reads all values of each header in wire order. Exactly one valid parent is required.
    /// Joins state values with commas and discards the entire state if the result is invalid.
    pub fn extract<'a, 'b>(
        parents: impl IntoIterator<Item = &'a [u8]>,
        states: impl IntoIterator<Item = &'b [u8]>,
    ) -> Option<Self> {
        let mut parents = parents.into_iter();
        let raw = parents.next()?;
        if parents.next().is_some() {
            return None;
        }
        Some(Self {
            traceparent: parse_parent(str::from_utf8(raw).ok()?)?,
            tracestate: join_states(states),
        })
    }

    /// Returns the 32 lowercase hexadecimal digits identifying the trace.
    pub fn trace_id(&self) -> &str {
        &self.traceparent()[TRACE_ID]
    }

    /// Returns the 16 lowercase hexadecimal digits identifying the upstream span.
    pub fn span_id(&self) -> &str {
        &self.traceparent()[SPAN_ID]
    }

    /// Returns the trace flags byte, including unrecognized bits.
    pub const fn flags(&self) -> u8 {
        const fn nibble(digit: u8) -> u8 {
            if digit <= b'9' {
                digit - b'0'
            } else {
                digit - b'a' + 10
            }
        }
        (nibble(self.traceparent[53]) << 4) | nibble(self.traceparent[54])
    }

    /// Checks the low bit of the trace flags for the sampled flag.
    pub const fn is_sampled(&self) -> bool {
        self.flags() & SAMPLED != 0
    }

    /// Reports whether the sender marked the low 56 bits of the trace ID as random.
    pub const fn is_random(&self) -> bool {
        self.flags() & RANDOM != 0
    }

    /// Returns the parent header to forward.
    pub fn traceparent(&self) -> &str {
        str::from_utf8(&self.traceparent).expect("validated ASCII traceparent")
    }

    /// Returns the combined vendor state, or `None` if absent or invalid.
    pub fn tracestate(&self) -> Option<&str> {
        self.tracestate.as_deref()
    }
}

#[inline]
fn encode_parent(trace_id: &[u8], span_id: &[u8], flags: u8) -> [u8; 55] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut header = [b'-'; 55];
    header[..2].copy_from_slice(b"00");
    header[TRACE_ID].copy_from_slice(trace_id);
    header[SPAN_ID].copy_from_slice(span_id);
    header[53] = HEX[usize::from(flags >> 4)];
    header[54] = HEX[usize::from(flags & 0x0f)];
    header
}

fn parse_parent(header: &str) -> Option<[u8; 55]> {
    let parent: &[u8; 55] = header
        .trim_matches([' ', '\t'])
        .as_bytes()
        .try_into()
        .ok()?;
    if !parent.starts_with(b"00-")
        || parent[TRACE_ID.end] != b'-'
        || parent[SPAN_ID.end] != b'-'
        || !is_valid_id(&parent[TRACE_ID])
        || !is_valid_id(&parent[SPAN_ID])
        || !is_lower_hex(&parent[53..])
    {
        return None;
    }
    Some(*parent)
}

#[inline]
fn is_lower_hex(bytes: &[u8]) -> bool {
    bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[inline]
fn is_valid_id(bytes: &[u8]) -> bool {
    is_lower_hex(bytes) && bytes.iter().any(|&b| b != b'0')
}

fn join_states<'a>(values: impl IntoIterator<Item = &'a [u8]>) -> Option<Arc<str>> {
    let mut values = values.into_iter();
    let first = values.next()?;
    if first.len() > MAX_STATE_BYTES {
        return None;
    }
    let mut joined = Cow::Borrowed(str::from_utf8(first).ok()?);
    for value in values {
        if joined.len() + 1 + value.len() > MAX_STATE_BYTES {
            return None;
        }
        let value = str::from_utf8(value).ok()?;
        let buffer = joined.to_mut();
        buffer.push(',');
        buffer.push_str(value);
    }
    parse_state(&joined)
}

const MAX_STATE_BYTES: usize = 8192;

fn parse_state(raw: &str) -> Option<Arc<str>> {
    if raw.is_empty() || raw.len() > MAX_STATE_BYTES {
        return None;
    }
    let mut keys = [""; 32];
    let mut count = 0;
    for member in raw.split(',') {
        let member = member.trim_matches([' ', '\t']);
        if member.is_empty() {
            continue;
        }
        let (key, value) = member.split_once('=')?;
        if count == keys.len()
            || keys[..count].contains(&key)
            || key.len() > 256
            || value.is_empty()
            || value.len() > 256
            || !value.bytes().all(|b| (32..=126).contains(&b) && b != b'=')
        {
            return None;
        }
        let valid = |s: &str| {
            s.bytes()
                .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'*' | b'/'))
        };
        if let Some((tenant, system)) = key.split_once('@') {
            if tenant.len() > 241
                || system.len() > 14
                || !tenant.starts_with(|c: char| c.is_ascii_alphanumeric())
                || !system.starts_with(|c: char| c.is_ascii_lowercase())
                || !valid(tenant)
                || !valid(system)
            {
                return None;
            }
        } else if !key.starts_with(|c: char| c.is_ascii_lowercase()) || !valid(key) {
            return None;
        }
        keys[count] = key;
        count += 1;
    }
    (count != 0).then(|| Arc::from(raw))
}
