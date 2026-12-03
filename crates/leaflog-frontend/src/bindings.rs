//! Entity bindings for one grow (grow-page rework ticket 01): the
//! pickers for the seven binding roles, relocated from the overview's
//! live panel to the grow edit page — the single home for binding
//! setup. Onboarding step 1 (D078) picks the first bindings when a
//! grow is created; everything after that happens here. Writes go to
//! the unchanged bindings endpoint.

use std::collections::BTreeMap;

use crate::ErrorIf;
use crate::api;
use crate::i18n::{t, t_string, use_i18n};
use crate::labels::binding_role_label;
use crate::loader::{Loader, get};
use crate::ui;
use crate::ui::CardTitle;
use leaflog_core::role::Role;
use leptos::prelude::*;

/// The bindings endpoint's response: the role→entity map, the
/// optional Reference readings (D196), and the grow's dead-light
/// stance (D159).
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct BindingsView {
    /// The role→entity-id map the pickers edit.
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
    /// The role→entity-id map of the Reference readings; a role
    /// without an entry shows no second line.
    #[serde(default)]
    pub references: BTreeMap<String, String>,
    /// Whether a dead light entity reads as off for this grow.
    #[serde(default)]
    pub light_unavailable_as_off: bool,
}

/// The Home Assistant entity list the binding pickers offer (`GET
/// api/ha/entities`): the ids with their attributes; the pickers read
/// `entity_id` and `attributes.friendly_name`.
#[derive(Debug, Default, serde::Deserialize)]
pub struct EntityList {
    /// Every entity the Supervisor exposes.
    #[serde(default)]
    pub entities: Vec<serde_json::Value>,
}

/// The Entity bindings section of the grow edit page: one picker per
/// role, and under it the optional Reference reading picker (D196). A
/// change saves both maps immediately.
#[component]
#[allow(clippy::too_many_lines)] // declarative view code, not logic; see docs/DECISIONS.md
pub fn EntityBindings(grow_id: String, bindings_epoch: RwSignal<u64>) -> impl IntoView {
    let bindings = RwSignal::<BTreeMap<String, String>>::new(BTreeMap::new());
    let references = RwSignal::<BTreeMap<String, String>>::new(BTreeMap::new());
    let light_stance = RwSignal::<bool>::new(false);
    let entities = RwSignal::<Vec<serde_json::Value>>::new(Vec::new());
    let i18n = use_i18n();
    let path = format!("api/grows/{grow_id}/bindings");
    let page = Loader::new(i18n, move || {
        let path = path.clone();
        async move { get::<BindingsView>(i18n, &path).await }
    });
    let error = page.error();

    Effect::new(move |_| {
        page.load();
        page.side_get("api/ha/entities", move |list: EntityList| {
            entities.set(list.entities);
        });
    });
    Effect::new(move |_| {
        if let Some(view) = page.data().get() {
            bindings.set(view.bindings);
            references.set(view.references);
            light_stance.set(view.light_unavailable_as_off);
        }
    });

    // The stance save needs its own grow-id: `save_binding` moves the
    // original into its closure.
    let stance_grow_id = grow_id.clone();
    let reference_grow_id = grow_id.clone();
    let save_binding = move |role: Role, entity_id: String| {
        let grow_id = grow_id.clone();
        let mut current = bindings.get_untracked();
        if entity_id.is_empty() {
            current.remove(role.label());
        } else {
            current.insert(role.label().to_owned(), entity_id);
        }
        let body = serde_json::json!({
            "bindings": current,
            "references": references.get_untracked(),
            // Picker saves preserve the stance (D159).
            "light_unavailable_as_off": light_stance.get_untracked(),
        });
        page.run(
            async move {
                api::put::<serde_json::Value, serde_json::Value>(
                    &format!("api/grows/{grow_id}/bindings"),
                    &body,
                )
                .await
            },
            move |_| {
                // Saved bindings change what the grow's observed
                // reality says: bump the epoch so the Light Cycle
                // caption re-derives (D102).
                bindings_epoch.update(|epoch| *epoch += 1);
            },
        );
    };

    // A Reference reading saves through the same PUT with the tent
    // map untouched (D196); the entity lists never mix — the picker
    // keeps the tent's own entity out of its options.
    let save_reference = move |role: Role, entity_id: String| {
        let grow_id = reference_grow_id.clone();
        let mut current = references.get_untracked();
        if entity_id.is_empty() {
            current.remove(role.label());
        } else {
            current.insert(role.label().to_owned(), entity_id);
        }
        let body = serde_json::json!({
            "bindings": bindings.get_untracked(),
            "references": current,
            "light_unavailable_as_off": light_stance.get_untracked(),
        });
        page.run(
            async move {
                api::put::<serde_json::Value, serde_json::Value>(
                    &format!("api/grows/{grow_id}/bindings"),
                    &body,
                )
                .await
            },
            move |_| bindings_epoch.update(|epoch| *epoch += 1),
        );
    };

    // The stance toggle's save: same endpoint, same maps, the flag
    // flipped. The stance changes what dead hours mean, so the
    // observed caption re-derives too (D102/D159).
    let save_stance = move |checked: bool| {
        let grow_id = stance_grow_id.clone();
        let body = serde_json::json!({
            "bindings": bindings.get_untracked(),
            "references": references.get_untracked(),
            "light_unavailable_as_off": checked,
        });
        page.run(
            async move {
                let outcome = api::put::<serde_json::Value, serde_json::Value>(
                    &format!("api/grows/{grow_id}/bindings"),
                    &body,
                )
                .await;
                // A failed flip reverts the checkbox to the stored
                // stance.
                if outcome.is_err() {
                    light_stance.set(!checked);
                }
                outcome
            },
            move |_| {
                light_stance.set(checked);
                bindings_epoch.update(|epoch| *epoch += 1);
            },
        );
    };

    view! {
            <div class={format!("{} my-4", ui::card())}>
                <ErrorIf error />
                <CardTitle title=Signal::derive(move || t_string!(i18n, binding.heading).into_owned()) />
                <p class="text-base-content/70 text-sm">
                    {t!(i18n, binding.intro)}
                </p>
                <div class="grid gap-2 grid-cols-[repeat(auto-fill,minmax(14rem,1fr))]">
                    {Role::BINDABLE
                        .iter()
                        .map(|&role| {
                            let label = Signal::derive(move || binding_role_label(i18n.get_locale(), role));
                            let current = bindings;
                            let options = entities;
                            let save = save_binding.clone();
                            let bound_roles = bindings;
                            let stance = light_stance;
                            let save_flip = save_stance.clone();
                            let current_reference = references;
                            let save_ref = save_reference.clone();
                            view! {
                                <div class="flex flex-col gap-1">
                                <ui::Field label=label>
                                    <select class="select" data-binding=role.label()
                                        prop:value=move || {
                                            // Re-apply when the option list lands
                                            // too: a value set before its option
                                            // exists clamps to the empty string.
                                            let _ = options.get();
                                            current.get().get(role.label()).cloned().unwrap_or_default()
                                        }
                                        on:change=move |ev| {
                                            save(role, event_target_value(&ev));
                                        }
                                    >
                                        <option value="">{t!(i18n, binding.unbound)}</option>
                                        {move || {
                                            options
                                                .get()
                                                .iter()
                                                .map(|entity| {
                                                    let id = entity["entity_id"]
                                                        .as_str()
                                                        .unwrap_or_default()
                                                        .to_owned();
                                                    let name = entity["attributes"]["friendly_name"]
                                                        .as_str()
                                                        .unwrap_or(&id)
                                                        .to_owned();
                                                    view! {
                                                        <option value=id>
                                                            {format!("{name} ({id})")}
                                                        </option>
                                                    }
                                                })
                                                .collect::<Vec<_>>()
                                        }}
                                    </select>
                                    // The dead-light stance rides on the light
                                    // row: only a bound light can be flaky
                                    // (D159).
                                    {move || {
                                        if role == Role::Light
                                            && bound_roles.get().contains_key(Role::Light.label())
                                        {
                                            let save_flip = save_flip.clone();
                                            view! {
                                                <label class="fieldset mt-1">
                                                    <span class="fieldset-label">
                                                        {t_string!(i18n, binding.unavailable_as_off)}
                                                    </span>
                                                    <input class="checkbox" type="checkbox"
                                                        data-stance="light_unavailable_as_off"
                                                        prop:checked=move || stance.get()
                                                        on:change=move |ev| {
                                                            save_flip(event_target_checked(&ev));
                                                        }
                                                    />
                                                    <span class="text-xs text-base-content/70">
                                                        {t_string!(i18n, binding.unavailable_as_off_hint)}
                                                    </span>
                                                </label>
                                            }
                                            .into_any()
                                        } else {
                                            ().into_any()
                                        }
                                    }}
                                </ui::Field>
    {role.takes_reference().then(|| view! {
                                    <ui::Field label=Signal::derive(move || t_string!(i18n, binding.reference_label).into_owned())>
                                        <select class="select" data-reference=role.label()
                                            prop:value=move || {
                                                let _ = options.get();
                                                current_reference.get().get(role.label()).cloned().unwrap_or_default()
                                            }
                                            on:change=move |ev| {
                                                save_ref(role, event_target_value(&ev));
                                            }
                                        >
                                            <option value="">{t!(i18n, binding.reference_unbound)}</option>
                                            {move || {
                                                let tent = current.get().get(role.label()).cloned();
                                                options
                                                    .get()
                                                    .iter()
                                                    .filter(|entity| {
                                                        entity["entity_id"].as_str() != tent.as_deref()
                                                    })
                                                    .map(|entity| {
                                                        let id = entity["entity_id"]
                                                            .as_str()
                                                            .unwrap_or_default()
                                                            .to_owned();
                                                        let name = entity["attributes"]["friendly_name"]
                                                            .as_str()
                                                            .unwrap_or(&id)
                                                            .to_owned();
                                                        view! {
                                                            <option value=id>
                                                                {format!("{name} ({id})")}
                                                            </option>
                                                        }
                                                    })
                                                    .collect::<Vec<_>>()
                                            }}
                                        </select>
                                    </ui::Field>
        })}
                                </div>
                            }
                        })
                        .collect::<Vec<_>>()}
                </div>
            </div>
        }
}
