# Régression des commandes de piste et validation de chevauchement texte

Date : 2026-11-16  
Composant : `native/track-content-desktop/src/editing_studio/timeline_edit.rs`  
Réf UI : `native/track-content-desktop/src/app/editing_studio_composition_ui/track_controls.rs`

## Symptôme observé

Dans le Studio de montage (**Montage vidéo**), les icônes d'entête de chaque piste (cadenas 🔒, visibilité/œil 👁️, coupure son/haut-parleur 🔊, et actions du menu ⋮) ne réagissaient plus aux clics, donnant l'impression d'une régression totale des contrôles de piste. Une bannière rouge affichait en haut à gauche :
`Les clips texte ne peuvent pas se chevaucher sur un même rôle.`

## Cause racine démontrée

Dans `native/track-content-desktop/src/editing_studio/timeline_edit.rs`, la méthode `Composition::apply_timeline_edit` applique les modifications d'édition de la timeline.
À la fin de la méthode, les validations d'intervalles temporels suivantes sont appelées :
```rust
if !skip_interval_overlap_validation {
    validate_video_sequence(&candidate.video_clips)?;
    validate_text_sequence(&candidate.text_clips, &candidate.text_audio.treatments)?;
}
```
Auparavant, `skip_interval_overlap_validation` n'était activé que pour `TimelineEdit::Delete { ripple: false }`.
Toutes les autres actions, y compris les mutations d'état de piste (`SetTrackState`, `RenameTrack`, `MoveTrack`, `DeleteTrack`), étaient soumises à `validate_text_sequence`.

Lorsque le projet ouvert (ex. *L'énigme de Chevaline*) contient des clips texte dont les intervalles se chevauchent sur un même rôle (notamment les cartons de titrage sur la piste 3), `validate_text_sequence` renvoie systématiquement :
`Err("Les clips texte ne peuvent pas se chevaucher sur un même rôle.")`

Par conséquent :
1. Le clic sur l'icône de verrou (🔒) émet `TimelineEdit::SetTrackState`.
2. `apply_timeline_edit` modifie bien `candidate.tracks`, mais échoue juste après sur `validate_text_sequence`.
3. L'édition est annulée par `apply_edit`, le message d'erreur est stocké dans `workspace.composition.error`, et l'état de la piste n'est jamais persisté.
4. Le même blocage se produisait pour l'œil (visibilité), le haut-parleur (mute) et les actions de renommage/déplacement de piste dans le menu ⋮.

En outre, l'icône `≡` (trois barres horizontales) à l'extrême gauche est un simple marqueur visuel passif de type (`studio-track-type-marker` avec tooltip "Piste mixte" au hover) ; elle ne possède aucune action de clic ou de glisser-déposer de piste, ce qui renforçait l'impression que toute la rangée d'icônes était inactive.

## Correction appliquée

Dans `timeline_edit.rs`, `skip_interval_overlap_validation` a été étendu à toutes les opérations qui ne déplacent, n'insèrent ni ne redimensionnent de clips :
- `TimelineEdit::SetTrackState` (verrouillage, visibilité, mute)
- `TimelineEdit::RenameTrack`, `TimelineEdit::MoveTrack`, `TimelineEdit::AddTrack`, `TimelineEdit::DeleteTrack`
- `TimelineEdit::SetAspectRatio`, `TimelineEdit::SetFitMode`
- `TimelineEdit::AddMarker`, `TimelineEdit::DeleteMarker`
- `TimelineEdit::SetKeyframe`, `TimelineEdit::RemoveKeyframe`
- `TimelineEdit::AddClipEffect`, `TimelineEdit::SetClipEffectIntensity`, `TimelineEdit::SetClipEffectEnabled`, `TimelineEdit::RemoveClipEffect`

La validation structurelle générale (`candidate.validate()?`) continue de protéger l'intégrité de la composition, mais les chevauchements temporels préexistants de texte ou de vidéo ne bloquent plus les commandes de piste.

## Vérification

1. Ajout du test unitaire `track_state_and_metadata_edits_succeed_even_when_text_clips_overlap` dans `timeline_edit.rs` (vérifie que `SetTrackState` et `RenameTrack` réussissent même avec des clips texte se chevauchant, alors qu'un `Move` de clip reste rejeté).
2. Validation via `cargo check --manifest-path native/track-content-desktop/Cargo.toml --tests`.
