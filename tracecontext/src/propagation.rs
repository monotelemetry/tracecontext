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
    /// Hides inherited trace context while preserving other scope bindings.
    pub const UNSET: Binding = CURRENT.unset();

    /// Borrows the trace context in this scope, if present.
    pub fn from_scope(scope: &Scope) -> Option<&Self> {
        scope.get(&CURRENT)
    }

    /// Clones the active trace context, if present.
    ///
    /// Use `scopes::Scope::bind` for a synchronous block. Drop the guard before awaiting.
    /// For async work, import `scopes::ScopedExt` and call `bind` on the future.
    /// Each poll uses the supplied trace context and restores the caller's context on return.
    ///
    /// ```
    /// use scopes::ScopedExt;
    /// use tracecontext::TraceContext;
    ///
    /// # let example = async {
    /// let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    /// let trace = TraceContext::from_headers(parent, None).unwrap();
    /// let work = async { TraceContext::current() };
    /// let seen = work.bind(trace).await;
    ///
    /// assert_eq!(seen.unwrap().traceparent(), parent);
    /// assert!(TraceContext::current().is_none());
    /// # };
    /// # let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    /// # assert!(std::future::Future::poll(std::pin::pin!(example), &mut cx).is_ready());
    /// ```
    pub fn current() -> Option<Self> {
        CURRENT.get()
    }
}

/// Derives a request scope, clearing inherited remote state for an invalid or missing parent.
pub fn receive<'a, I>(base: &Scope, values: impl Fn(&'static str) -> I) -> Scope
where
    I: IntoIterator<Item = &'a [u8]>,
{
    match TraceContext::extract(values(TRACEPARENT), values(TRACESTATE)) {
        Some(parent) => base.with(parent),
        None => base.with(TraceContext::UNSET),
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
