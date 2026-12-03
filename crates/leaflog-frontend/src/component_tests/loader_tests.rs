//! `Loader::side_get` (D193): the value reaches its callback, a failure
//! raises the banner, and an answer from a superseded cycle writes
//! nothing.

use leptos::prelude::*;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

use super::support::*;
use crate::loader::{Loader, get};

wasm_bindgen_test_configure!(run_in_browser);

/// Mounts a page whose primary load reads `api/primary` (rendered as
/// `data · error`); returns the mounted page, its loader and the `side`
/// slot a test's side request writes into.
fn page() -> (
    Mounted<impl IntoView>,
    Loader<String>,
    RwSignal<Option<String>>,
) {
    let side = RwSignal::new(None::<String>);
    let handle = RwSignal::new(None::<Loader<String>>);
    let mount = Mounted::new(move || {
        with_i18n(move || {
            let i18n = crate::i18n::use_i18n();
            let page = Loader::new(i18n, move || get::<String>(i18n, "api/primary"));
            handle.set(Some(page));
            Effect::new(move |_| page.load());
            view! {
                <p>
                    {move || page.data().get()}
                    {" · "}
                    {move || page.error().get()}
                </p>
            }
        })
    });
    let page = handle.get_untracked().expect("the page mounted");
    (mount, page, side)
}

/// Issues the page's side request: `api/side` lands in `side`.
fn side_request(page: &Loader<String>, side: RwSignal<Option<String>>) {
    page.side_get("api/side", move |value: String| side.set(Some(value)));
}

fn stub(primary: (u16, &'static str), side: (u16, &'static str)) -> FetchStub {
    FetchStub::new(move |method, url, _body| {
        let answer = match (method, url.rsplit('/').next()) {
            ("GET", Some("primary")) => primary,
            ("GET", Some("side")) => side,
            _ => return (404, String::new()),
        };
        (answer.0, answer.1.to_owned())
    })
}

#[wasm_bindgen_test(async)]
async fn a_side_get_hands_its_value_over_and_leaves_a_failed_banner_up() {
    fresh_environment();
    let _stub = stub((500, "primary down"), (200, "\"listed\""));
    let (mount, page, side) = page();
    wait_for(|| page.settled().get_untracked()).await;
    side_request(&page, side);
    wait_for(|| side.try_get_untracked().flatten().is_some()).await;
    assert_eq!(side.get_untracked().as_deref(), Some("listed"));
    assert!(
        mount.text().contains("500"),
        "the primary load owns the banner: {}",
        mount.text()
    );
}

#[wasm_bindgen_test(async)]
async fn a_failed_side_get_raises_the_banner() {
    fresh_environment();
    let _stub = stub((200, "\"primary\""), (500, "side down"));
    let (mount, page, _side) = page();
    wait_for(|| page.settled().get_untracked()).await;
    side_request(&page, RwSignal::new(None));
    wait_for(|| page.error().try_get_untracked().flatten().is_some()).await;
    assert!(mount.text().contains("500"), "{}", mount.text());
}

#[wasm_bindgen_test(async)]
async fn a_side_answer_from_a_superseded_cycle_writes_nothing() {
    fresh_environment();
    let _stub = stub((200, "\"fresh\""), (200, "\"stale\""));
    let (_mount, page, side) = page();
    side_request(&page, side);
    page.load();
    wait_for(|| page.settled().get_untracked() && !page.busy().get_untracked()).await;
    assert!(
        side.try_get_untracked().flatten().is_none(),
        "the superseded answer reached the callback"
    );
    assert_eq!(
        page.data().try_get_untracked().flatten().as_deref(),
        Some("fresh")
    );
    assert!(
        fetch_calls()
            .iter()
            .any(|call| call.url.ends_with("/api/side"))
    );
}

#[wasm_bindgen_test(async)]
async fn a_side_failure_from_a_superseded_cycle_raises_nothing() {
    fresh_environment();
    let _stub = stub((200, "\"fresh\""), (500, "stale and failing"));
    let (_mount, page, side) = page();
    side_request(&page, side);
    page.load();
    wait_for(|| page.settled().get_untracked() && !page.busy().get_untracked()).await;
    assert!(page.error().try_get_untracked().flatten().is_none());
    assert!(side.try_get_untracked().flatten().is_none());
}
