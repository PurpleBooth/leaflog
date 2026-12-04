//! The page-level request loop above the HTTP adapter (`api`): a
//! [`Loader<T>`] owns one page load's data, loading flag, localized
//! error and refresh revision, and [`get`] is the GET every page fetch
//! goes through — a deadline per request, and one retry after a pause
//! when the first attempt stalls or fails transiently (D203). Mutations
//! run through [`Loader::run`] with neither: a retried write could land
//! twice (D180). A page's second and third GET run through
//! [`Loader::side_get`] under the same cycle rule (D193).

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

/// The pause before the retry. A dropped connection or a gateway error
/// from the ingress proxy is a blip — the backend restarting behind it
/// — and a second attempt a second later usually lands; a longer wait
/// would only delay the banner when it does not (D203).
const RETRY_BACKOFF_MS: u32 = 1_000;

/// The attempts one page GET gets, at most.
const ATTEMPTS: u32 = 2;

/// A failure a second attempt can mend (D203): the request never
/// completed — status 0, the backend restarting behind the ingress
/// proxy or a dropped connection — or the proxy answered gateway-class
/// (502/503/504; the backend's own "Home Assistant unreachable" is a
/// 503). Any other status is the backend's answer, and repeats.
#[must_use]
const fn transient(failure: &ApiFailure) -> bool {
    failure.status == 0 || matches!(failure.status, 502..=504)
}

/// A page's GET: `api::get` raced against [`REQUEST_TIMEOUT_MS`] and
/// retried once by itself, after a [`RETRY_BACKOFF_MS`] pause, when the
/// first attempt stalls or fails transiently ([`transient`]), so the page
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
        || TimeoutFuture::new(RETRY_BACKOFF_MS),
        transient,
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

/// The list recovery (ticket 02, D203) as pure control flow: at most
/// [`ATTEMPTS`] attempts, each raced against a fresh deadline, a
/// `pause()` between them. A stalled attempt — [`race_timeout`] yielding
/// `None` — or one that fails `transient`ly is retried; any other
/// outcome is final, and a last attempt that stalls gives up with
/// `give_up()`. Generic over the attempt, deadline and pause factories
/// so the timeout/retry semantics are unit-testable natively
/// (gloo-net and gloo-timers themselves are not).
// WASM is single-threaded; the gloo timer/request types are not `Send`
// and `spawn_local` does not require it (same allowance as api.rs).
#[allow(clippy::future_not_send)] // see docs/DECISIONS.md
async fn retry_once_after_timeout<T, E, Attempt, Deadline, Pause>(
    mut attempt: impl FnMut() -> Attempt,
    mut deadline: impl FnMut() -> Deadline,
    mut pause: impl FnMut() -> Pause,
    transient: impl Fn(&E) -> bool,
    give_up: impl FnOnce() -> E,
) -> Result<T, E>
where
    Attempt: Future<Output = Result<T, E>>,
    Deadline: Future<Output = ()>,
    Pause: Future<Output = ()>,
{
    for attempt_number in 1..=ATTEMPTS {
        if attempt_number > 1 {
            pause().await;
        }
        match race_timeout(attempt(), deadline()).await {
            Some(Ok(value)) => return Ok(value),
            // The backend answered, or this was the last attempt: the
            // failure stands.
            Some(Err(failure)) if attempt_number == ATTEMPTS || !transient(&failure) => {
                return Err(failure);
            }
            // A transient failure on the first attempt, or a stall (the
            // deadline lapsed with the request still in flight): the
            // retry gets one more chance.
            Some(Err(_)) | None => {}
        }
    }
    // Only a stall on the last attempt reaches this far; a failed
    // attempt returned its own failure above.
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
    use super::{ApiFailure, retry_once_after_timeout, transient};
    use std::cell::Cell;
    use std::future::{Future, pending, ready};
    use std::pin::Pin;
    use std::time::Duration;

    type Outcome = Pin<Box<dyn Future<Output = Result<&'static str, &'static str>>>>;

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
            || -> Outcome {
                let stalled = attempts.get() == 0;
                attempts.set(attempts.get() + 1);
                if stalled {
                    Box::pin(pending()) // the stalled request never answers
                } else {
                    Box::pin(ready(Ok("landed"))) // the retry answers
                }
            },
            || native_deadline(1),
            || native_deadline(1),
            |_: &&str| false,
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
            || -> Outcome {
                attempts.set(attempts.get() + 1);
                Box::pin(pending()) // every attempt stalls
            },
            || native_deadline(1),
            || native_deadline(1),
            |_: &&str| false,
            || "gave up",
        ));
        assert_eq!(outcome, Err("gave up"));
        assert_eq!(attempts.get(), 2);
    }

    // A transient failure — a dropped connection, the proxy's 502 —
    // gets the retry too, after exactly one pause (D203).
    #[test]
    fn transient_failure_is_retried_after_one_pause() {
        let attempts = Cell::new(0_u32);
        let pauses = Cell::new(0_u32);
        let outcome = futures::executor::block_on(retry_once_after_timeout(
            || -> Outcome {
                let first = attempts.get() == 0;
                attempts.set(attempts.get() + 1);
                Box::pin(if first {
                    ready(Err("transient"))
                } else {
                    ready(Ok("landed"))
                })
            },
            || native_deadline(1_000),
            || {
                pauses.set(pauses.get() + 1);
                native_deadline(1)
            },
            |failure: &&str| *failure == "transient",
            || "gave up",
        ));
        assert_eq!(outcome, Ok("landed"));
        assert_eq!(attempts.get(), 2);
        assert_eq!(pauses.get(), 1);
    }

    // The backend's own answer — a 404, a 500 — is final: a retry
    // would only repeat it, so there is no pause and no second attempt.
    #[test]
    fn a_final_failure_is_not_retried() {
        let attempts = Cell::new(0_u32);
        let pauses = Cell::new(0_u32);
        let outcome = futures::executor::block_on(retry_once_after_timeout(
            || -> Outcome {
                attempts.set(attempts.get() + 1);
                Box::pin(ready(Err("final")))
            },
            || native_deadline(1_000),
            || {
                pauses.set(pauses.get() + 1);
                native_deadline(1)
            },
            |failure: &&str| *failure != "final",
            || "gave up",
        ));
        assert_eq!(outcome, Err("final"));
        assert_eq!(attempts.get(), 1);
        assert_eq!(pauses.get(), 0);
    }

    // A transient failure followed by a stall gives up with the
    // timeout text: the retry's stall is the page's answer.
    #[test]
    fn transient_failure_then_a_stall_gives_up() {
        let attempts = Cell::new(0_u32);
        let pauses = Cell::new(0_u32);
        let outcome = futures::executor::block_on(retry_once_after_timeout(
            || -> Outcome {
                let first = attempts.get() == 0;
                attempts.set(attempts.get() + 1);
                let attempt: Outcome = if first {
                    Box::pin(ready(Err("transient")))
                } else {
                    Box::pin(pending())
                };
                Box::pin(attempt)
            },
            || native_deadline(1),
            || {
                pauses.set(pauses.get() + 1);
                native_deadline(1)
            },
            |failure: &&str| *failure == "transient",
            || "gave up",
        ));
        assert_eq!(outcome, Err("gave up"));
        assert_eq!(attempts.get(), 2);
        assert_eq!(pauses.get(), 1);
    }

    // The transient classes (D203): status 0 — the request never
    // completed — and the proxy's gateway statuses; anything else is
    // the backend's answer.
    #[test]
    fn transient_failures_are_transport_noise_and_gateway_statuses() {
        let failure = |status| ApiFailure {
            status,
            message: None,
        };
        for status in [0, 502, 503, 504] {
            assert!(transient(&failure(status)), "{status} is transient");
        }
        for status in [400, 401, 404, 409, 422, 500, 501, 505] {
            assert!(!transient(&failure(status)), "{status} is final");
        }
    }
}
