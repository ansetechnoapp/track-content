//! Survie des retouches humaines d'une LiveScene quand un agent régénère son contenu :
//! fusion de `sceneOverrides`, rattachement aux éléments renommés, mise de côté des orphelines.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

const ORPHANS_KEY: &str = "orphanedElements";
/// Deux textes identiques à 80 % désignent le même élément.
const TEXT_MATCH_RATIO: f64 = 0.8;
const MAX_COMPARED_CHARS: usize = 240;

/// Que faire des retouches humaines déjà enregistrées lors d'un `craft-update`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverrideMergePolicy {
    /// Les retouches humaines gardent le dessus ; un élément envoyé à `null` est réinitialisé.
    #[default]
    PreserveHuman,
    /// Les champs envoyés remplacent les anciens ; le reste est gardé.
    MergePatch,
    /// L'état envoyé remplace tout.
    ResetAll,
}

/// Élément `[data-tc-id]` réellement présent dans la scène rendue.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SceneDomElement {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MigratedOverride {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverrideReconciliation {
    pub migrated: Vec<MigratedOverride>,
    pub orphaned: Vec<String>,
}

fn object_at<'a>(overrides: Option<&'a Value>, key: &str) -> Option<&'a Map<String, Value>> {
    overrides?.get(key)?.as_object()
}

/// Identifiants des éléments qui portent une retouche non vide.
pub fn edited_element_ids(overrides: Option<&Value>) -> Vec<String> {
    object_at(overrides, "elements")
        .into_iter()
        .flatten()
        .filter(|(_, patch)| patch.as_object().is_some_and(|fields| !fields.is_empty()))
        .map(|(id, _)| id.clone())
        .collect()
}

fn added_items(overrides: Option<&Value>) -> &[Value] {
    overrides
        .and_then(|value| value.get("added"))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn item_id(item: &Value) -> Option<&str> {
    item.get("id").and_then(Value::as_str)
}

/// Pose les champs de `top` sur `base` ; un champ `null` l'efface.
fn overlay_fields(base: &Value, top: &Value) -> Value {
    let (Some(base), Some(top)) = (base.as_object(), top.as_object()) else {
        return top.clone();
    };
    let mut merged = base.clone();
    for (field, value) in top {
        if value.is_null() {
            merged.remove(field);
        } else {
            merged.insert(field.clone(), value.clone());
        }
    }
    Value::Object(merged)
}

fn merge_added(existing: &[Value], requested: &[Value], human_wins: bool) -> Vec<Value> {
    let mut merged = existing.to_vec();
    for item in requested {
        match merged
            .iter_mut()
            .find(|kept| item_id(kept).is_some() && item_id(kept) == item_id(item))
        {
            Some(_) if human_wins => {}
            Some(kept) => *kept = overlay_fields(kept, item),
            None => merged.push(item.clone()),
        }
    }
    merged
}

/// Retouches à enregistrer, à partir de celles du clip et de celles envoyées par l'appelant.
pub fn merge_scene_overrides(
    existing: Option<&Value>,
    requested: Option<&Value>,
    policy: OverrideMergePolicy,
) -> Option<Value> {
    if policy == OverrideMergePolicy::ResetAll {
        return requested.cloned();
    }
    let (Some(existing), Some(requested)) = (existing, requested) else {
        return existing.or(requested).cloned();
    };
    let human_wins = policy == OverrideMergePolicy::PreserveHuman;

    let mut elements = object_at(Some(existing), "elements")
        .cloned()
        .unwrap_or_default();
    for (id, patch) in object_at(Some(requested), "elements").into_iter().flatten() {
        if patch.is_null() {
            elements.remove(id);
            continue;
        }
        let next = match elements.get(id) {
            Some(kept) if human_wins => overlay_fields(patch, kept),
            Some(kept) => overlay_fields(kept, patch),
            None => patch.clone(),
        };
        elements.insert(id.clone(), next);
    }

    let mut merged = overlay_fields(existing, requested);
    merged["elements"] = Value::Object(elements);
    merged["added"] = Value::Array(merge_added(
        added_items(Some(existing)),
        added_items(Some(requested)),
        human_wins,
    ));
    let mut orphans = object_at(Some(requested), ORPHANS_KEY)
        .cloned()
        .unwrap_or_default();
    if let Some(kept) = object_at(Some(existing), ORPHANS_KEY) {
        orphans.extend(kept.clone());
    }
    if orphans.is_empty() {
        if let Some(fields) = merged.as_object_mut() {
            fields.remove(ORPHANS_KEY);
        }
    } else {
        merged[ORPHANS_KEY] = Value::Object(orphans);
    }
    Some(merged)
}

/// Retouches sans les orphelines : elles ne changent pas l'image, donc ni le HTML ni le cache.
pub fn without_orphans(mut overrides: Value) -> Value {
    if let Some(fields) = overrides.as_object_mut() {
        fields.remove(ORPHANS_KEY);
    }
    overrides
}

fn normalize(text: &str) -> Vec<char> {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .chars()
        .take(MAX_COMPARED_CHARS)
        .collect()
}

/// Part de caractères communs entre deux textes (distance d'édition), de 0 à 1.
fn text_similarity(a: &str, b: &str) -> f64 {
    let (a, b) = (normalize(a), normalize(b));
    let longest = a.len().max(b.len());
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = diagonal + usize::from(ca != cb);
            diagonal = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(diagonal + 1);
        }
    }
    1.0 - row[b.len()] as f64 / longest as f64
}

fn same_element(old: &SceneDomElement, new: &SceneDomElement) -> bool {
    if old.kind != new.kind {
        return false;
    }
    let label = normalize(&old.label);
    (!label.is_empty() && label == normalize(&new.label))
        || text_similarity(&old.text, &new.text) >= TEXT_MATCH_RATIO
}

/// Retouches dont l'élément n'existe pas dans la scène rendue.
pub fn missing_element_ids(overrides: Option<&Value>, dom: &[SceneDomElement]) -> Vec<String> {
    let present: HashSet<&str> = dom
        .iter()
        .map(|element| element.id.as_str())
        .chain(added_items(overrides).iter().filter_map(item_id))
        .collect();
    edited_element_ids(overrides)
        .into_iter()
        .filter(|id| !present.contains(id.as_str()))
        .collect()
}

/// Rattache chaque retouche orpheline au seul nouvel élément qui lui ressemble ; sinon la met de
/// côté dans `orphanedElements`. `old_dom` et `new_dom` sont lus sans aucune retouche appliquée.
pub fn reconcile_overrides(
    overrides: &mut Value,
    old_dom: &[SceneDomElement],
    new_dom: &[SceneDomElement],
) -> OverrideReconciliation {
    let missing = missing_element_ids(Some(overrides), new_dom);
    let edited: HashSet<String> = edited_element_ids(Some(overrides)).into_iter().collect();
    let known: HashSet<&str> = old_dom.iter().map(|element| element.id.as_str()).collect();
    let candidates: Vec<&SceneDomElement> = new_dom
        .iter()
        .filter(|element| !edited.contains(&element.id) && !known.contains(element.id.as_str()))
        .collect();
    let matches: Vec<(String, Option<String>)> = missing
        .into_iter()
        .map(|old_id| {
            let target = old_dom
                .iter()
                .find(|element| element.id == old_id)
                .and_then(|old| {
                    let mut alike = candidates.iter().filter(|new| same_element(old, new));
                    let first = alike.next()?;
                    alike.next().is_none().then(|| first.id.clone())
                });
            (old_id, target)
        })
        .collect();

    let mut outcome = OverrideReconciliation::default();
    for (old_id, target) in &matches {
        // Deux retouches ne peuvent pas revendiquer le même élément.
        let target = target
            .as_ref()
            .filter(|id| matches.iter().filter(|(_, other)| other.as_ref() == Some(id)).count() == 1);
        let Some(patch) = overrides
            .get_mut("elements")
            .and_then(Value::as_object_mut)
            .and_then(|elements| elements.remove(old_id))
        else {
            continue;
        };
        if let Some(new_id) = target {
            overrides["elements"][new_id.as_str()] = patch;
            outcome.migrated.push(MigratedOverride {
                from: old_id.clone(),
                to: new_id.clone(),
            });
        } else {
            if !overrides[ORPHANS_KEY].is_object() {
                overrides[ORPHANS_KEY] = json!({});
            }
            overrides[ORPHANS_KEY][old_id.as_str()] = patch;
            outcome.orphaned.push(old_id.clone());
        }
    }
    outcome
}

/// Ce qu'un agent doit savoir des retouches humaines avant de régénérer une scène.
pub fn human_overrides_summary(overrides: Option<&Value>) -> Value {
    let modified = edited_element_ids(overrides);
    let added = added_items(overrides).len();
    let has_human_edits = !modified.is_empty() || added > 0;
    let mut summary = json!({
        "hasHumanEdits": has_human_edits,
        "modifiedElementIds": modified,
        "addedElementsCount": added,
    });
    if has_human_edits {
        summary["instruction"] = json!(
            "Conserver strictement ces data-tc-id lors de toute régénération de scène."
        );
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(id: &str, kind: &str, label: &str, text: &str) -> SceneDomElement {
        SceneDomElement {
            id: id.to_owned(),
            kind: kind.to_owned(),
            label: label.to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn preserve_human_keeps_human_fields_above_the_agent_base() {
        let human = json!({ "elements": { "title": { "dx": 40 } }, "added": [{ "id": "a1", "text": "Humain" }] });
        let agent = json!({
            "elements": { "title": { "dx": 5, "color": "#fff" }, "card": { "dy": 3 } },
            "added": [{ "id": "a1", "text": "Agent" }, { "id": "a2" }]
        });
        let merged =
            merge_scene_overrides(Some(&human), Some(&agent), OverrideMergePolicy::PreserveHuman)
                .unwrap();
        assert_eq!(merged["elements"]["title"], json!({ "dx": 40, "color": "#fff" }));
        assert_eq!(merged["elements"]["card"]["dy"], 3);
        assert_eq!(merged["added"][0]["text"], "Humain");
        assert_eq!(merged["added"].as_array().unwrap().len(), 2);

        let reset = json!({ "elements": { "title": null } });
        let merged =
            merge_scene_overrides(Some(&human), Some(&reset), OverrideMergePolicy::PreserveHuman)
                .unwrap();
        assert!(merged["elements"].as_object().unwrap().is_empty());
        assert_eq!(merged["added"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn merge_patch_and_reset_all_follow_the_caller() {
        let human = json!({ "elements": { "title": { "dx": 40, "dy": 2 } }, "added": [] });
        let agent = json!({ "elements": { "title": { "dx": 5 } } });
        let patched =
            merge_scene_overrides(Some(&human), Some(&agent), OverrideMergePolicy::MergePatch)
                .unwrap();
        assert_eq!(patched["elements"]["title"], json!({ "dx": 5, "dy": 2 }));
        assert_eq!(
            merge_scene_overrides(Some(&human), Some(&agent), OverrideMergePolicy::ResetAll),
            Some(agent)
        );
        assert_eq!(
            merge_scene_overrides(Some(&human), None, OverrideMergePolicy::ResetAll),
            None
        );
        assert_eq!(
            serde_json::from_value::<OverrideMergePolicy>(json!("reset_all")).unwrap(),
            OverrideMergePolicy::ResetAll
        );
    }

    #[test]
    fn reconciliation_migrates_a_unique_match_and_orphans_the_rest() {
        let mut overrides = json!({
            "elements": { "line-0": { "dx": 12 }, "gone": { "dy": 9 }, "kept": { "dx": 1 } },
            "added": []
        });
        let old_dom = [
            element("line-0", "text", "Titre", "Make coûte moins cher"),
            element("gone", "card", "Carte", "Zapier"),
            element("kept", "text", "", "Reste"),
        ];
        let new_dom = [
            element("headline", "text", "Accroche", "Make coûte moins cher !"),
            element("kept", "text", "", "Reste"),
        ];
        let outcome = reconcile_overrides(&mut overrides, &old_dom, &new_dom);
        assert_eq!(
            outcome.migrated,
            [MigratedOverride { from: "line-0".into(), to: "headline".into() }]
        );
        assert_eq!(outcome.orphaned, ["gone"]);
        assert_eq!(overrides["elements"]["headline"]["dx"], 12);
        assert_eq!(overrides["elements"]["kept"]["dx"], 1);
        assert_eq!(overrides["orphanedElements"]["gone"]["dy"], 9);
        assert_eq!(without_orphans(overrides).get("orphanedElements"), None);
    }

    #[test]
    fn ambiguous_matches_are_never_guessed() {
        let mut overrides = json!({ "elements": { "a": { "dx": 1 }, "b": { "dx": 2 } } });
        let old_dom = [
            element("a", "card", "Carte", ""),
            element("b", "card", "Carte", ""),
        ];
        let new_dom = [element("c", "card", "Carte", "")];
        let outcome = reconcile_overrides(&mut overrides, &old_dom, &new_dom);
        assert!(outcome.migrated.is_empty());
        assert_eq!(outcome.orphaned.len(), 2);

        let mut overrides = json!({ "elements": { "a": { "dx": 1 } } });
        let new_dom = [
            element("c", "card", "Carte", ""),
            element("d", "card", "Carte", ""),
        ];
        let outcome = reconcile_overrides(&mut overrides, &old_dom, &new_dom);
        assert_eq!(outcome.orphaned, ["a"]);
    }

    #[test]
    fn summary_lists_only_real_edits() {
        let overrides =
            json!({ "elements": { "line-0": { "dx": 3 }, "vide": {} }, "added": [{ "id": "x" }] });
        let summary = human_overrides_summary(Some(&overrides));
        assert_eq!(summary["hasHumanEdits"], true);
        assert_eq!(summary["modifiedElementIds"], json!(["line-0"]));
        assert_eq!(summary["addedElementsCount"], 1);
        assert!(summary["instruction"].is_string());
        assert_eq!(human_overrides_summary(None)["hasHumanEdits"], false);
    }
}
