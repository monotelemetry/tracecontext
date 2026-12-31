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

use std::fmt;
use std::str::FromStr;

/// A malformed or unsupported `traceparent` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceParentError;

impl fmt::Display for TraceParentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid W3C traceparent header")
    }
}

impl std::error::Error for TraceParentError {}

/// A validated W3C `traceparent` value. Parse an incoming header with [`str::parse`].
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TraceParent {
    header: Box<str>,
    flags: u8,
}

impl TraceParent {
    /// Builds a version 00 parent. Returns `None` unless both IDs are nonzero lowercase
    /// hexadecimal strings of 32 and 16 digits respectively.
    pub fn new(trace_id: &str, span_id: &str, flags: u8) -> Option<Self> {
        if !is_valid_hex_id(trace_id.as_bytes(), 32) || !is_valid_hex_id(span_id.as_bytes(), 16) {
            return None;
        }
        Some(Self {
            header: format!("00-{trace_id}-{span_id}-{flags:02x}").into_boxed_str(),
            flags,
        })
    }

    /// Returns the header value without surrounding HTTP whitespace.
    pub fn as_str(&self) -> &str {
        &self.header
    }

    /// Returns the 32 lowercase hexadecimal digits identifying the trace.
    pub fn trace_id(&self) -> &str {
        &self.header[3..35]
    }

    /// Returns the 16 lowercase hexadecimal digits identifying the upstream span.
    pub fn span_id(&self) -> &str {
        &self.header[36..52]
    }

    /// Returns the trace flags byte, including unrecognized bits.
    pub const fn flags(&self) -> u8 {
        self.flags
    }

    /// Returns the two hexadecimal digits encoding the trace flags.
    pub fn flags_hex(&self) -> &str {
        &self.header[53..55]
    }

    /// Checks the low bit of the trace flags for the sampled flag.
    pub const fn is_sampled(&self) -> bool {
        (self.flags & 0x01) != 0
    }
}

impl fmt::Display for TraceParent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.header)
    }
}

impl fmt::Debug for TraceParent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TraceParent({self})")
    }
}

impl FromStr for TraceParent {
    type Err = TraceParentError;

    fn from_str(header: &str) -> Result<Self, Self::Err> {
        let header = header.trim_matches([' ', '\t']);
        if header.len() > 512 || !header.bytes().all(|b| b.is_ascii_graphic() && b != b',') {
            return Err(TraceParentError);
        }
        let mut parts = header.splitn(5, '-');
        let version = parts.next().ok_or(TraceParentError)?;
        let trace_id = parts.next().ok_or(TraceParentError)?;
        let span_id = parts.next().ok_or(TraceParentError)?;
        let flags_raw = parts.next().ok_or(TraceParentError)?;

        if version.len() != 2 || !is_lower_hex(version.as_bytes()) || version == "ff" {
            return Err(TraceParentError);
        }
        if let Some(suffix) = parts.next()
            && (version == "00" || suffix.is_empty())
        {
            return Err(TraceParentError);
        }
        if !is_valid_hex_id(trace_id.as_bytes(), 32) || !is_valid_hex_id(span_id.as_bytes(), 16) {
            return Err(TraceParentError);
        }
        let fb = flags_raw.as_bytes();
        if fb.len() != 2 || !is_lower_hex(fb) {
            return Err(TraceParentError);
        }
        let flags = u8::from_str_radix(flags_raw, 16).map_err(|_| TraceParentError)?;
        Ok(Self {
            header: header.into(),
            flags,
        })
    }
}

fn is_lower_hex(bytes: &[u8]) -> bool {
    bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_valid_hex_id(bytes: &[u8], expected_len: usize) -> bool {
    bytes.len() == expected_len && is_lower_hex(bytes) && bytes.iter().any(|&b| b != b'0')
}
