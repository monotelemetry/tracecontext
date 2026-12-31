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

#![doc = include_str!("../DESIGN.md")]
#![forbid(unsafe_code)]

mod parent;

pub use self::parent::TraceParent;
pub use self::parent::TraceParentError;

/// Header name for the incoming parent and trace flags.
pub const TRACEPARENT: &str = "traceparent";
/// Header name for vendor-specific trace state.
pub const TRACESTATE: &str = "tracestate";

/// A valid parent and optional vendor state for forwarding to another service.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TraceContext {
    parent: TraceParent,
    state: Option<Box<str>>,
}

impl TraceContext {
    /// Parses one parent and optional state. An invalid parent returns `None`.
    /// Invalid state is discarded without losing the parent.
    pub fn from_headers(parent: &str, state: Option<&str>) -> Option<Self> {
        let parent = parent.parse().ok()?;
        let state = state.filter(|s| valid_state(s)).map(Box::from);
        Some(Self { parent, state })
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
        let parent = str::from_utf8(raw).ok()?.parse().ok()?;
        let state = join_states(states);
        Some(Self { parent, state })
    }

    /// Borrows the parsed parent for access to the incoming span ID and flags.
    pub fn parent(&self) -> &TraceParent {
        &self.parent
    }

    /// Returns the 32 lowercase hexadecimal digits identifying this trace.
    pub fn trace_id(&self) -> &str {
        self.parent.trace_id()
    }

    /// Returns the parent header to forward, preserving the version and any extensions.
    pub fn traceparent(&self) -> &str {
        self.parent.as_str()
    }

    /// Returns the combined vendor state, or `None` if absent or invalid.
    pub fn tracestate(&self) -> Option<&str> {
        self.state.as_deref()
    }
}

impl From<TraceParent> for TraceContext {
    fn from(parent: TraceParent) -> Self {
        Self {
            parent,
            state: None,
        }
    }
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
