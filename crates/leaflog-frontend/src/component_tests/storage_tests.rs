use super::support::*;
use wasm_bindgen_test::wasm_bindgen_test;

use crate::storage::{self, StorageKey};

#[wasm_bindgen_test]
fn a_missing_key_reads_as_the_default() {
    fresh_environment();
    assert_eq!(
        storage::load::<Vec<String>>(StorageKey::QuickAddRecents),
        Vec::<String>::new()
    );
    assert_eq!(storage::load_label(StorageKey::HistoryWindow), "");
}

#[wasm_bindgen_test]
fn a_corrupt_value_reads_as_the_default() {
    fresh_environment();
    eval(r#"localStorage.setItem("leaflog.quick-add-recents", "{\"broken\":")"#);
    eval(r#"localStorage.setItem("leaflog.quick-add-last", "[] is not a map")"#);
    assert_eq!(
        storage::load::<Vec<String>>(StorageKey::QuickAddRecents),
        Vec::<String>::new()
    );
    assert!(
        storage::load::<std::collections::BTreeMap<String, serde_json::Value>>(
            StorageKey::QuickAddLast
        )
        .is_empty(),
        "a non-object value reads as no remembered entries"
    );
    assert_eq!(
        storage::load_label(StorageKey::QuickAddRecents),
        "{\"broken\":",
        "a label is read raw; the caller normalizes it"
    );
}

#[wasm_bindgen_test]
fn json_values_and_raw_labels_round_trip() {
    fresh_environment();
    let recents = vec!["water".to_owned(), "feed".to_owned()];
    storage::store(StorageKey::QuickAddRecents, &recents);
    assert_eq!(
        storage::load::<Vec<String>>(StorageKey::QuickAddRecents),
        recents
    );
    assert_eq!(
        local_storage("leaflog.quick-add-recents"),
        "[\"water\",\"feed\"]"
    );
    storage::store_label(StorageKey::HistoryWindow, "month");
    assert_eq!(storage::load_label(StorageKey::HistoryWindow), "month");
    assert_eq!(
        local_storage("leaflog.history-window"),
        "month",
        "the chart window stays a bare label: the e2e suite reads it raw"
    );
}
