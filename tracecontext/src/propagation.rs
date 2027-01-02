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

use std::borrow::Cow;

use scopes::Binding;
use scopes::Key;
use scopes::Scope;
use scopes::ScopeGuard;

use crate::TRACEPARENT;
use crate::TRACESTATE;
use crate::TraceContext;

static CURRENT: Key<TraceContext> = Key::new();

impl From<TraceContext> for Binding {
    fn from(trace: TraceContext) -> Self {
        CURRENT.value(trace)
    }
}

impl TraceContext {
    /// Borrows the trace context in this scope, if present.
    pub fn from_scope(scope: &Scope) -> Option<&Self> {
        scope.get(&CURRENT)
    }

    /// Clones the active trace context, if present.
    pub fn current() -> Option<Self> {
        CURRENT.get()
    }

    /// Shadows this key until the guard drops. Drop the guard before awaiting.
    pub fn bind(self) -> ScopeGuard {
        Binding::from(self).bind()
    }
}

/// Derives a request scope, clearing inherited remote state for an invalid or missing parent.
pub fn receive<'a, I>(base: &Scope, values: impl Fn(&'static str) -> I) -> Scope
where
    I: IntoIterator<Item = &'a [u8]>,
{
    match TraceContext::extract(values(TRACEPARENT), values(TRACESTATE)) {
        Some(parent) => base.with(parent),
        None => base.without(&CURRENT),
    }
}

/// Forwards the received pair unless either outgoing header is already present.
pub fn inject<'a, 's, I>(
    scope: &'s Scope,
    values: impl Fn(&'static str) -> I,
) -> Vec<(&'static str, Cow<'s, str>)>
where
    I: IntoIterator<Item = &'a [u8]>,
{
    let mut headers = Vec::new();
    if let Some(trace) = TraceContext::from_scope(scope)
        && values(TRACEPARENT).into_iter().next().is_none()
        && values(TRACESTATE).into_iter().next().is_none()
    {
        headers.push((TRACEPARENT, Cow::Borrowed(trace.traceparent())));
        if let Some(state) = trace.tracestate() {
            headers.push((TRACESTATE, Cow::Borrowed(state)));
        }
    }
    headers
}
