//! The page-level request loop above the HTTP adapter (`api`): a
//! [`Loader<T>`] owns one page load's data, loading flag, localized
//! error and refresh revision, and [`get`] is the GET every page fetch
//! goes through — a deadline per request, one silent retry after a
//! stall. Mutations run through [`Loader::run`] with neither: a retried
//! write could land twice (D180). A page's second and third GET run
//! through [`Loader::side_get`] under the same cycle rule (D193).

use std::fmt;
use std::future::Future;

use futures::future::{Either, LocalBoxFuture};
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_i18n::{I18nContext, td_string};
use serde::de::DeserializeOwned;

use crate::api::{self, ApiFailure};
use crate::i18n::Locale;

/// How long one request may run before it is abandoned and tried
/// again (a stalled request must never pin a page).
const REQUEST_TIMEOUT_MS: u32 = 10_000;

/// A page's GET: `api::get` raced against [`REQUEST_TIMEOUT_MS`] and
/// retried once by itself when the first attempt stalls, so the page
/// heals without a hard refresh.
///
/// # Errors
///
/// Returns the request's [`ApiFailure`], or a status-0 failure carrying
/// the localized `errors.request_timeout` text once the retry stalls
/// too.
// WASM is single-threaded; the gloo timer type is not `Send` and
// `spawn_local` does not require it (same allowance as api.rs).
#[allow(clippy::future_not_send)] // see docs/DECISIONS.md
pub async fn get<T: DeserializeOwned>(
    i18n: I18nContext<Locale>,
    path: &str,
) -> Result<T, ApiFailure> {
    retry_once_after_timeout(
        || api::get::<T>(path),
        || TimeoutFuture::new(REQUEST_TIMEOUT_MS),
        || ApiFailure {
            status: 0,
            message: Some(
                td_string!(
                    i18n.get_locale_untracked(),
                    errors.request_timeout,
                    path = path
                )
                .into_owned(),
            ),
        },
    )
    .await
}

/// The boxed fetch closure a [`Loader`] runs per load cycle.
type Fetcher<T> = Box<dyn Fn() -> LocalBoxFuture<'static, Result<T, ApiFailure>> + Send + Sync>;

/// One page load: the fetched data (`None` until the first success),
/// the loading flag of the current cycle, the localized error text and
/// the revision every refresh bumps. `Copy` like a signal, so a page
/// states its fetch once and its view, handlers and effects read
/// [`Loader::data`], [`Loader::loading`] and [`Loader::error`] freely.
pub struct Loader<T> {
    i18n: I18nContext<Locale>,
    fetcher: StoredValue<Fetcher<T>>,
    data: RwSignal<Option<T>>,
    error: RwSignal<Option<String>>,
    loading: RwSignal<bool>,
    settled: RwSignal<bool>,
    side_requests: RwSignal<u32>,
    revision: RwSignal<u64>,
    cycle: RwSignal<u64>,
}

impl<T> Clone for Loader<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Loader<T> {}

impl<T: Send + Sync + 'static> fmt::Debug for Loader<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Loader")
            .field("loaded", &self.data.try_with_untracked(Option::is_some))
            .field("error", &self.error.try_get_untracked())
            .field("loading", &self.loading.try_get_untracked())
            .field("side_requests", &self.side_requests.try_get_untracked())
            .field("revision", &self.revision.try_get_untracked())
            .finish_non_exhaustive()
    }
}

impl<T: Send + Sync + 'static> Loader<T> {
    /// Collects the fetcher, reads nothing: the first load is the
    /// page's call (an effect keyed on the route, a retry button).
    pub fn new<F, Fut>(i18n: I18nContext<Locale>, fetcher: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, ApiFailure>> + 'static,
    {
        Self {
            i18n,
            fetcher: StoredValue::new(Box::new(move || Box::pin(fetcher()))),
            data: RwSignal::new(None),
            error: RwSignal::new(None),
            loading: RwSignal::new(false),
            settled: RwSignal::new(false),
            side_requests: RwSignal::new(0),
            revision: RwSignal::new(0),
            cycle: RwSignal::new(0),
        }
    }

    /// Runs one load cycle: `loading` rises, the fetcher runs, a
    /// success replaces the data and clears the error, a failure
    /// raises the error text and keeps the previous data. A cycle
    /// that settles after a newer one started writes nothing.
    pub fn load(&self) {
        let this = *self;
        this.loading.set(true);
        self.cycle.update(|cycle| *cycle += 1);
        let cycle = self.cycle.get_untracked();
        spawn_local(async move {
            let outcome = this.fetcher.with_value(|fetch| fetch()).await;
            if this.cycle.get_untracked() != cycle {
                return;
            }
            match outcome {
                Ok(value) => {
                    this.data.set(Some(value));
                    this.error.set(None);
                }
                Err(failure) => this.fail(&failure),
            }
            this.loading.set(false);
            this.settled.set(true);
        });
    }

    /// Bumps the revision (sections that fetch their own window, the
    /// story, re-run on it) and runs a load cycle.
    pub fn refresh(&self) {
        self.revision.update(|revision| *revision += 1);
        self.load();
    }

    /// Runs a refresh only while an error is showing and no cycle is
    /// in flight: the Retry button keeps the banner up through the
    /// stall, and a second click mid-stall would run an overlapping
    /// refresh whose stale task re-raises the banner a healed run just
    /// cleared.
    pub fn retry(&self) {
        if self.error.get_untracked().is_some() && !self.loading.get_untracked() {
            self.refresh();
        }
    }

    /// Runs one side request — a mutation, an appended window — and
    /// `on_ok` with its value. The loader holds `busy` for the
    /// request's duration; a success clears the error, a failure
    /// raises its text.
    pub fn run<R: 'static, Fut>(&self, request: Fut, on_ok: impl FnOnce(R) + 'static)
    where
        Fut: Future<Output = Result<R, ApiFailure>> + 'static,
    {
        let this = *self;
        spawn_local(async move {
            let _busy = BusyGuard::enter(this.side_requests);
            match request.await {
                Ok(value) => {
                    this.error.set(None);
                    on_ok(value);
                }
                Err(failure) => this.fail(&failure),
            }
        });
    }

    /// Runs a GET beside the page's data — the second and third request
    /// a page makes — under `load`'s cycle rule: an answer from a
    /// superseded cycle is dropped, so a slow response never overwrites
    /// what a newer cycle showed. A failure raises the error text; a
    /// success leaves it alone, because the banner is the primary load's
    /// to clear (D193).
    pub fn side_get<R, P>(&self, path: P, on_ok: impl FnOnce(R) + 'static)
    where
        R: DeserializeOwned + 'static,
        P: Into<String>,
    {
        let this = *self;
        let cycle = this.cycle.get_untracked();
        let path = path.into();
        spawn_local(async move {
            let _busy = BusyGuard::enter(this.side_requests);
            match get(this.i18n, &path).await {
                Ok(value) => {
                    if this.cycle.try_get_untracked() == Some(cycle) {
                        on_ok(value);
                    }
                }
                Err(failure) => {
                    if this.cycle.try_get_untracked() == Some(cycle) {
                        this.fail(&failure);
                    }
                }
            }
        });
    }

    /// Raises the error text of a failure the page handled itself.
    pub fn fail(&self, failure: &ApiFailure) {
        let text = api::failure_text(failure, self.i18n.get_locale_untracked());
        self.error.set(Some(text));
    }

    /// Marks the loader busy until the guard drops — for a page task
    /// that awaits several requests in a row (a photo jump).
    #[must_use]
    pub fn busy_guard(&self) -> BusyGuard {
        BusyGuard::enter(self.side_requests)
    }

    /// The fetched data, `None` until the first success.
    pub const fn data(&self) -> RwSignal<Option<T>> {
        self.data
    }

    /// The localized error text, shared with the page's mutation
    /// failures (the banner's Dismiss clears it).
    pub const fn error(&self) -> RwSignal<Option<String>> {
        self.error
    }

    /// Whether a load cycle is in flight.
    pub fn loading(&self) -> Signal<bool> {
        self.loading.into()
    }

    /// Whether the first load cycle has finished, successfully or
    /// not: an empty state waits for it so it never flashes before
    /// the data arrives.
    pub fn settled(&self) -> Signal<bool> {
        self.settled.into()
    }

    /// Whether anything is in flight: a load cycle or a side request.
    pub fn busy(&self) -> Signal<bool> {
        let (loading, side_requests) = (self.loading, self.side_requests);
        Signal::derive(move || loading.get() || side_requests.get() > 0)
    }

    /// The refresh revision: bumped by every [`Loader::refresh`].
    pub fn revision(&self) -> Signal<u64> {
        self.revision.into()
    }
}

/// Holds the loader's side-request count up for a task's lifetime.
pub struct BusyGuard {
    side_requests: RwSignal<u32>,
}

impl BusyGuard {
    fn enter(side_requests: RwSignal<u32>) -> Self {
        side_requests.update(|count| *count += 1);
        Self { side_requests }
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        // The owner may already be disposed when a task outlives its
        // page; a disposed signal must not panic the drop.
        let _ = self
            .side_requests
            .try_update(|count| *count = count.saturating_sub(1));
    }
}

impl fmt::Debug for BusyGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BusyGuard")
            .field("side_requests", &self.side_requests.try_get_untracked())
            .finish()
    }
}

/// The list recovery (ticket 02) as pure control flow: at most two
/// attempts, each raced against a fresh deadline. A stalled attempt —
/// [`race_timeout`] yielding `None` — is retried once by itself; any
/// other outcome is final, and a second stall gives up with
/// `give_up()`. Generic over the attempt and deadline factories so the
/// timeout/retry semantics are unit-testable natively (gloo-net and
/// gloo-timers themselves are not).
// WASM is single-threaded; the gloo timer/request types are not `Send`
// and `spawn_local` does not require it (same allowance as api.rs).
#[allow(clippy::future_not_send)] // see docs/DECISIONS.md
async fn retry_once_after_timeout<T, E, Attempt, Deadline>(
    mut attempt: impl FnMut() -> Attempt,
    mut deadline: impl FnMut() -> Deadline,
    give_up: impl FnOnce() -> E,
) -> Result<T, E>
where
    Attempt: Future<Output = Result<T, E>>,
    Deadline: Future<Output = ()>,
{
    for _ in 0..2 {
        match race_timeout(attempt(), deadline()).await {
            Some(Ok(value)) => return Ok(value),
            Some(Err(failure)) => return Err(failure),
            // The deadline lapsed with the request still in flight:
            // fall through to the retry — or, on the second attempt,
            // to the give-up error.
            None => {}
        }
    }
    Err(give_up())
}

/// Races one task against one deadline: `Some(outcome)` when the task
/// lands first, `None` once the deadline lapses (the losing task
/// future is dropped with the race, so a stalled request never
/// lingers).
// WASM is single-threaded; the gloo timer/request types are not `Send`
// and `spawn_local` does not require it (same allowance as api.rs).
#[allow(clippy::future_not_send)] // see docs/DECISIONS.md
async fn race_timeout<T, D>(task: impl Future<Output = T>, deadline: D) -> Option<T>
where
    D: Future<Output = ()>,
{
    futures::pin_mut!(task);
    futures::pin_mut!(deadline);
    match futures::future::select(task, deadline).await {
        Either::Left((outcome, _timer)) => Some(outcome),
        Either::Right(((), _task)) => None,
    }
}

#[cfg(test)]
mod timeout_retry_tests {
    use super::retry_once_after_timeout;
    use std::cell::Cell;
    use std::future::{Future, pending, ready};
    use std::pin::Pin;
    use std::time::Duration;

    /// A native deadline that lapses after `ms` milliseconds (std
    /// thread + oneshot). gloo's timer is wasm-only, so the tests
    /// drive the retry loop with plain futures instead.
    fn native_deadline(ms: u64) -> Pin<Box<dyn Future<Output = ()>>> {
        let (sender, receiver) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = sender.send(());
        });
        Box::pin(async move {
            let _ = receiver.await;
        })
    }

    // The ticket-02 recovery: a stalled request is retried by itself,
    // and the page takes the retry's answer — a fresh attempt, not
    // the future that never answered.
    #[test]
    fn stalled_first_attempt_is_retried_and_the_retry_lands() {
        let attempts = Cell::new(0_u32);
        let outcome = futures::executor::block_on(retry_once_after_timeout(
            || -> Pin<Box<dyn Future<Output = Result<&'static str, &'static str>>>> {
                let stalled = attempts.get() == 0;
                attempts.set(attempts.get() + 1);
                if stalled {
                    Box::pin(pending()) // the stalled request never answers
                } else {
                    Box::pin(ready(Ok("landed"))) // the retry answers
                }
            },
            || native_deadline(1),
            || "gave up",
        ));
        assert_eq!(outcome, Ok("landed"));
        assert_eq!(attempts.get(), 2);
    }

    // A request that keeps timing out gives up: two attempts total,
    // then the give-up error — never a page pinned forever.
    #[test]
    fn kept_stalling_gives_up_after_one_retry() {
        let attempts = Cell::new(0_u32);
        let outcome = futures::executor::block_on(retry_once_after_timeout(
            || -> Pin<Box<dyn Future<Output = Result<&'static str, &'static str>>>> {
                attempts.set(attempts.get() + 1);
                Box::pin(pending()) // every attempt stalls
            },
            || native_deadline(1),
            || "gave up",
        ));
        assert_eq!(outcome, Err("gave up"));
        assert_eq!(attempts.get(), 2);
    }
}
