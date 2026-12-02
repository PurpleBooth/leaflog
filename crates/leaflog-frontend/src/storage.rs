//! The browser's localStorage keys the frontend owns (D179): one typed
//! read and write per encoding, tolerant of a missing, locked-down or
//! corrupt area — a value that cannot be read is the same as none.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Every key the frontend persists across reloads. The names are the
/// wire contract the e2e suite reads back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageKey {
    /// The last quick-add picks, most recent first, as the actions' wire
    /// keys (D127).
    QuickAddRecents,
    /// The structured values logged last per action type (D167).
    QuickAddLast,
    /// The shared chart window as a bare wire label (`day` / `week` /
    /// `month`).
    HistoryWindow,
}

impl StorageKey {
    /// The namespaced name under the browser's storage.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::QuickAddRecents => "leaflog.quick-add-recents",
            Self::QuickAddLast => "leaflog.quick-add-last",
            Self::HistoryWindow => "leaflog.history-window",
        }
    }
}

fn area() -> Option<web_sys::Storage> {
    web_sys::window().and_then(|window| window.local_storage().ok().flatten())
}

/// Reads the key's JSON document; a missing, unreadable or corrupt value
/// yields `T::default()`.
#[must_use]
pub fn load<T: DeserializeOwned + Default>(key: StorageKey) -> T {
    area()
        .and_then(|storage| storage.get_item(key.name()).ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Writes the key's JSON document; a locked-down storage area is ignored.
pub fn store<T: Serialize>(key: StorageKey, value: &T) {
    if let Some(storage) = area()
        && let Ok(raw) = serde_json::to_string(value)
    {
        let _ = storage.set_item(key.name(), &raw);
    }
}

/// Reads the key's bare label; a missing or unreadable value yields an
/// empty string.
#[must_use]
pub fn load_label(key: StorageKey) -> String {
    area()
        .and_then(|storage| storage.get_item(key.name()).ok().flatten())
        .unwrap_or_default()
}

/// Writes the key's bare label; a locked-down storage area is ignored.
pub fn store_label(key: StorageKey, label: &str) {
    if let Some(storage) = area() {
        let _ = storage.set_item(key.name(), label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_storage_keys_are_namespaced_to_leaflog() {
        assert_eq!(
            StorageKey::QuickAddRecents.name(),
            "leaflog.quick-add-recents"
        );
        assert_eq!(StorageKey::QuickAddLast.name(), "leaflog.quick-add-last");
        assert_eq!(StorageKey::HistoryWindow.name(), "leaflog.history-window");
    }
}
