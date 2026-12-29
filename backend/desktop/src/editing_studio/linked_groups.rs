//! Parité CapCut pour les groupes liés (`linked_clip_groups` : Ctrl+G / Ctrl+Maj+G / Ctrl+B).
//!
//! Centralise les opérations de dissolution complète, d'expansion de sélection et de scission
//! propre en 2 groupes indépendants (moitié gauche / moitié droite) lors d'un `Ctrl+B`, sans
//! alourdir `composition.rs`.

use std::collections::{HashMap, HashSet};

use super::composition::Composition;

impl Composition {
    /// Dissout intégralement le groupe lié contenant `clip_id` (comportement CapCut « Séparer »).
    pub fn dissolve_linked_group_for_clip(&mut self, clip_id: &str) -> bool {
        let before = self.linked_clip_groups.len();
        self.linked_clip_groups
            .retain(|group| !group.iter().any(|member| member == clip_id));
        if self.linked_clip_groups.len() == before {
            return false;
        }
        self.normalize_linked_clip_groups();
        true
    }

    /// Dissout tout groupe lié intersectant `clip_ids`.
    pub fn dissolve_linked_groups_for_clips(&mut self, clip_ids: &[String]) -> bool {
        let targets: HashSet<&str> = clip_ids.iter().map(String::as_str).collect();
        if targets.is_empty() {
            return false;
        }
        let before = self.linked_clip_groups.len();
        self.linked_clip_groups
            .retain(|group| !group.iter().any(|member| targets.contains(member.as_str())));
        if self.linked_clip_groups.len() == before {
            return false;
        }
        self.normalize_linked_clip_groups();
        true
    }

    /// Étend une sélection de clips à tous les membres des groupes liés correspondants.
    pub fn expand_linked_group_ids(&self, seed_ids: &[String]) -> Vec<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut ordered: Vec<String> = Vec::new();
        for id in seed_ids {
            if seen.insert(id.clone()) {
                ordered.push(id.clone());
            }
        }
        let mut expanded = true;
        while expanded {
            expanded = false;
            for group in &self.linked_clip_groups {
                if group.iter().any(|member| seen.contains(member)) {
                    for member in group {
                        if seen.insert(member.clone()) {
                            ordered.push(member.clone());
                            expanded = true;
                        }
                    }
                }
            }
        }
        ordered
    }

    /// Rattache un clip issu d'une découpe uniquement aux instances de gabarits (sans fusionner
    /// la moitié droite dans le même `linked_clip_groups` que la moitié gauche).
    pub fn attach_split_clip_to_template_instances(&mut self, original_id: &str, split_id: &str) {
        for instance in &mut self.template_instances {
            if instance.member_clip_ids.iter().any(|m| m == original_id)
                && !instance.member_clip_ids.iter().any(|m| m == split_id)
                && let Some(member_index) = instance
                    .member_clip_ids
                    .iter()
                    .position(|member| member == original_id)
            {
                instance
                    .member_clip_ids
                    .insert(member_index + 1, split_id.to_owned());
                for role_clip_ids in instance.role_clip_ids.values_mut() {
                    if let Some(role_index) = role_clip_ids
                        .iter()
                        .position(|member| member == original_id)
                    {
                        role_clip_ids.insert(role_index + 1, split_id.to_owned());
                        break;
                    }
                }
            }
        }
    }

    /// Scinde proprement les `linked_clip_groups` après un `Ctrl+B` multi-clips :
    /// pour chaque groupe contenant au moins 2 clips découpés `(left_id, right_id)`,
    /// les moitiés gauches restent dans le groupe existant et les moitiés droites forment
    /// un nouveau groupe indépendant (jamais fusionnées dans le groupe de gauche).
    pub fn split_linked_groups_for_pairs(&mut self, split_pairs: &[(String, String)]) {
        if split_pairs.is_empty() {
            return;
        }
        let right_by_left: HashMap<&str, &str> = split_pairs
            .iter()
            .map(|(left, right)| (left.as_str(), right.as_str()))
            .collect();
        let mut new_right_groups: Vec<Vec<String>> = Vec::new();
        for group in &self.linked_clip_groups {
            let mut right_members: Vec<String> = group
                .iter()
                .filter_map(|member| right_by_left.get(member.as_str()).map(|r| (*r).to_owned()))
                .collect();
            if right_members.len() >= 2 {
                right_members.sort();
                right_members.dedup();
                new_right_groups.push(right_members);
            }
        }
        self.linked_clip_groups.extend(new_right_groups);
        self.normalize_linked_clip_groups();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::{CompositionTrack, TextAlignment, TextClip};

    fn comp_with_text_clips(ids_and_tracks: &[(&str, &str)]) -> Composition {
        let mut comp = Composition::blank("proj_grp", "Group Test");
        let mut tracks = Vec::new();
        for &(_, tid) in ids_and_tracks {
            if !tracks.iter().any(|t: &CompositionTrack| t.track_id == tid) {
                tracks.push(CompositionTrack {
                    track_id: tid.to_owned(),
                    name: tid.to_owned(),
                    locked: false,
                    visible: true,
                    muted: false,
                });
            }
        }
        comp.tracks = tracks;
        for &(cid, tid) in ids_and_tracks {
            comp.text_clips.push(TextClip {
                clip_id: cid.to_owned(),
                track_id: tid.to_owned(),
                start_us: 0,
                duration_us: 4_000_000,
                text: cid.to_owned(),
                font_size_px: 32.0,
                color_hex: "#FFFFFF".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            });
        }
        comp
    }

    #[test]
    fn dissolve_linked_group_removes_entire_three_clip_group() {
        let mut comp = comp_with_text_clips(&[("c1", "t1"), ("c2", "t2"), ("c3", "t3")]);
        comp.link_clip_group(vec!["c1".into(), "c2".into(), "c3".into()])
            .unwrap();
        assert_eq!(comp.linked_clip_groups.len(), 1);
        assert!(comp.dissolve_linked_group_for_clip("c2"));
        assert!(comp.linked_clip_groups.is_empty());
        assert!(!comp.dissolve_linked_group_for_clip("c2"));
    }

    #[test]
    fn split_linked_groups_creates_two_independent_groups() {
        let mut comp = comp_with_text_clips(&[
            ("l1", "t1"),
            ("l2", "t2"),
            ("r1", "t1"),
            ("r2", "t2"),
        ]);
        comp.link_clip_group(vec!["l1".into(), "l2".into()]).unwrap();
        comp.split_linked_groups_for_pairs(&[
            ("l1".to_owned(), "r1".to_owned()),
            ("l2".to_owned(), "r2".to_owned()),
        ]);
        assert_eq!(comp.linked_clip_groups.len(), 2);
        let left_grp = comp.linked_clip_group("l1").unwrap();
        let right_grp = comp.linked_clip_group("r1").unwrap();
        assert_eq!(left_grp, &["l1", "l2"]);
        assert_eq!(right_grp, &["r1", "r2"]);
    }

    #[test]
    fn expand_linked_group_ids_returns_all_members() {
        let mut comp = comp_with_text_clips(&[("a", "t1"), ("b", "t2"), ("c", "t3")]);
        comp.link_clip_group(vec!["a".into(), "b".into()]).unwrap();
        let expanded = comp.expand_linked_group_ids(&["a".into()]);
        assert_eq!(expanded, vec!["a".to_owned(), "b".to_owned()]);
    }
}
