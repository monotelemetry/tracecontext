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

#[cfg(feature = "propagation")]
/// Scoped header forwarding for transports that do not create spans.
pub mod propagation;

/// Header name for the incoming parent and trace flags.
pub const TRACEPARENT: &str = "traceparent";
/// Header name for vendor-specific trace state.
pub const TRACESTATE: &str = "tracestate";

/// A valid parent and optional vendor state for forwarding to another service.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TraceContext {
    parent: Box<str>,
    flags: u8,
    state: Option<Box<str>>,
}

impl TraceContext {
    /// Builds a version 00 parent. Returns `None` unless both IDs are nonzero lowercase
    /// hexadecimal strings of 32 and 16 digits respectively.
    pub fn new(trace_id: &str, span_id: &str, flags: u8) -> Option<Self> {
        if !is_valid_hex_id(trace_id.as_bytes(), 32) || !is_valid_hex_id(span_id.as_bytes(), 16) {
            return None;
        }
        Some(Self {
            parent: format!("00-{trace_id}-{span_id}-{flags:02x}").into_boxed_str(),
            flags,
            state: None,
        })
    }

    /// Parses one parent and optional state. An invalid parent returns `None`.
    /// Invalid state is discarded without losing the parent.
    pub fn from_headers(parent: &str, state: Option<&str>) -> Option<Self> {
        let (parent, flags) = parse_parent(parent)?;
        let state = state.filter(|s| valid_state(s)).map(Box::from);
        Some(Self {
            parent,
            flags,
            state,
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
        let (parent, flags) = parse_parent(str::from_utf8(raw).ok()?)?;
        let state = join_states(states);
        Some(Self {
            parent,
            flags,
            state,
        })
    }

    /// Returns the 32 lowercase hexadecimal digits identifying the trace.
    pub fn trace_id(&self) -> &str {
        &self.parent[3..35]
    }

    /// Returns the 16 lowercase hexadecimal digits identifying the upstream span.
    pub fn span_id(&self) -> &str {
        &self.parent[36..52]
    }

    /// Returns the trace flags byte, including unrecognized bits.
    pub const fn flags(&self) -> u8 {
        self.flags
    }

    /// Checks the low bit of the trace flags for the sampled flag.
    pub const fn is_sampled(&self) -> bool {
        (self.flags & 0x01) != 0
    }

    /// Reports whether the sender marked the low 56 bits of the trace ID as random.
    pub const fn is_random(&self) -> bool {
        self.flags & 0x02 != 0
    }

    /// Returns the parent header to forward, preserving the version and any extensions.
    pub fn traceparent(&self) -> &str {
        &self.parent
    }

    /// Returns the combined vendor state, or `None` if absent or invalid.
    pub fn tracestate(&self) -> Option<&str> {
        self.state.as_deref()
    }
}

fn parse_parent(header: &str) -> Option<(Box<str>, u8)> {
    let header = header.trim_matches([' ', '\t']);
    if header.len() > 512 || !header.bytes().all(|b| b.is_ascii_graphic() && b != b',') {
        return None;
    }
    let mut parts = header.splitn(5, '-');
    let version = parts.next()?;
    let trace_id = parts.next()?;
    let span_id = parts.next()?;
    let flags_raw = parts.next()?;

    if version.len() != 2 || !is_lower_hex(version.as_bytes()) || version == "ff" {
        return None;
    }
    if let Some(suffix) = parts.next()
        && (version == "00" || suffix.is_empty())
    {
        return None;
    }
    if !is_valid_hex_id(trace_id.as_bytes(), 32) || !is_valid_hex_id(span_id.as_bytes(), 16) {
        return None;
    }
    let fb = flags_raw.as_bytes();
    if fb.len() != 2 || !is_lower_hex(fb) {
        return None;
    }
    let flags = u8::from_str_radix(flags_raw, 16).ok()?;
    Some((header.into(), flags))
}

fn is_lower_hex(bytes: &[u8]) -> bool {
    bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_valid_hex_id(bytes: &[u8], expected_len: usize) -> bool {
    bytes.len() == expected_len && is_lower_hex(bytes) && bytes.iter().any(|&b| b != b'0')
}

fn join_states<'a>(values: impl IntoIterator<Item = &'a [u8]>) -> Option<Box<str>> {
    let mut joined = String::new();
    for (i, value) in values.into_iter().enumerate() {
        if joined.len() + value.len() + usize::from(i != 0) > MAX_STATE_BYTES {
            return None;
        }
        if i != 0 {
            joined.push(',');
        }
        joined.push_str(str::from_utf8(value).ok()?);
    }
    valid_state(&joined).then(|| joined.into_boxed_str())
}

const MAX_STATE_BYTES: usize = 8192;

fn valid_state(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > MAX_STATE_BYTES {
        return false;
    }
    let mut keys = Vec::new();
    for member in raw.split(',') {
        let member = member.trim_matches([' ', '\t']);
        if member.is_empty() {
            continue;
        }
        let Some((key, value)) = member.split_once('=') else {
            return false;
        };
        if keys.len() == 32
            || keys.contains(&key)
            || key.len() > 256
            || value.is_empty()
            || value.len() > 256
            || !value.bytes().all(|b| (32..=126).contains(&b) && b != b'=')
        {
            return false;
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
                return false;
            }
        } else if !key.starts_with(|c: char| c.is_ascii_lowercase()) || !valid(key) {
            return false;
        }
        keys.push(key);
    }
    !keys.is_empty()
}
