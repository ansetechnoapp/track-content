# Suppression d’un clip sur piste verrouillée — 12 novembre 2026

## Contexte

L’utilisateur demande de supprimer un élément de la timeline sans blocage. Le contexte observé est le projet **L’énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile**, dans **Montage vidéo**.

## Symptôme observé

L’image jointe montre un clip texte sélectionné, l’icône de verrou de piste, la corbeille et le bandeau « Les clips texte ne peuvent pas se chevaucher sur un même rôle ». Le fichier MP4 ne contient qu’une image (0,0333 s), donc il ne montre pas le geste. L’audit du code confirme toutefois que ce validateur global pouvait aussi annuler une suppression simple si un chevauchement restait dans le candidat. La capture live faite ensuite montrait une autre vue (**Texte**) et n’a pas été pilotée.

## Cause confirmée

Avant la correction présente dans l’arbre courant, `can_delete_selected()` exigeait une piste déverrouillée, et `Composition::apply_timeline_edit` appliquait aussi `ensure_clip_track_unlocked` à `Delete`. Une fois ce premier verrou levé, une seconde garde globale pouvait encore refuser `Delete` à cause d’un chevauchement texte ou vidéo préexistant, même si l’édition ne déplaçait aucun clip.

## Résolution

`can_delete_selected()` vérifie maintenant que la sélection existe et que le montage est modifiable, sans vérifier le verrou. `TimelineEdit::Delete` et `DeleteWithTrackRipple` peuvent retirer le clip sur une piste verrouillée. Une suppression directe `Delete { ripple: false }` hors séquence saute les validations globales d’overlap : elle ne déplace aucun autre intervalle, et cette exception permet de supprimer même si des conflits historiques subsistent. Les suppressions avec ripple, les membres de séquence et les autres transformations conservent leurs validations. La corbeille garde l’annulation **Ctrl+Z**. Le détail de conception et les captures de référence sont dans [la fiche de revue](../../design/native-desktop-mockups/timeline-delete-locked-clips-2026-11-12/README.md).

## Prévention

Le verrou de piste protège les transformations; il ne doit pas empêcher une suppression demandée explicitement. La suppression reste dans le domaine `TimelineEdit`, et une erreur sur le bandeau de chevauchement du texte doit être diagnostiquée séparément.

## Validation

- Tests ciblés : filtre `overlap` **16/16**; suppression sur piste verrouillée + Ctrl+Z **1/1**; capacité de la barre **1/1**; clic egui sur la corbeille verrouillée + Ctrl+Z **1/1**. Total **19/19**.
- `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi sous le bail Cargo partagé.
- `rustfmt --edition 2024 --config skip_children=true --check` sur les trois fichiers Rust du correctif et `git diff --check` ont réussi.
- Une première compilation de test a échoué pendant une sauvegarde concurrente de `editing_studio_text_audio_ui.rs`; les signatures du fichier ont changé entre l’erreur et la relecture. Les exécutions ciblées ultérieures et le `cargo check` ont réussi sur l’état stabilisé.

## Limites / risques

Le binaire Desktop destiné à l’usage n’a pas été publié ni relancé : l’arbre partagé contient de nombreux changements locaux sans rapport, et les charger ensemble dépasserait ce correctif ciblé. Le clic a été validé dans un contexte egui synthétique; la suppression dans la fenêtre utilisateur n’a pas été effectuée. La correction du ripple principal et du reflow de séquences est gardée séparément, car ces opérations déplacent d’autres clips.
