# Audit Architecte — Lot L1 (Lecteur central de montage)

- **Date :** 2026-12-06
- **Verdict initial :** 8 défauts détectés à l'audit ligne par ligne (CSS manquants, régressions de parité `egui`, bugs audio/vidéo, dépassement budget modularité 45 Ko).
- **Correction livrée :** `tc_v1.20.0_l1_audit_fixes.zip` (tous corrigés directement par l'Architecte).

## Défauts détectés et corrigés
1. **Classes CSS inexistantes dans `PreviewHeaderBar.svelte` et `PreviewTransportBar.svelte` :** les menus Format / Cadrage / Panneaux n'avaient aucun positionnement absolu ni style ni backdrop clic-extérieur (`.stage-menu`, `.stage-chip-btn`, `.dropdown-wrap`, `.stage-transport-btns` non définis). Restaurés sur le système canonique (`.stage-pop-anchor`, `.stage-dropdown`, `.stage-combo`, `.popover-backdrop`, `.transport-controls`) + `overflow: visible` sur `.stage-head` / `.stage-transport`.
2. **Régression de parité `egui` sur le menu `Panneaux` (`PreviewTransportBar.svelte`) :** 5 des 7 entrées (`Médias`, `Texte`, `Calques`, `Skills`, `Templates`, `Inspecteur`, `Bibliothèque`) avaient disparu. Toutes les 7 entrées restaurées à l'identique.
3. **Régressions de parité `egui` dans `PreviewHeaderBar.svelte` :** `quiz_clips` oubliés dans le cadrage, état `Mixte` perdu, synchronisation `solidColor` perdue, faux ratio `16:9` sur formats personnalisés paysage, condition `canShareSelection` trop permissive. Restaurés à 100 % sur `format_controls.rs`.
4. **Budget modularité violé (`studio.svelte.ts` à 49,6 Ko > 45 Ko) :** extraction de `src/lib/studio/studioPlayback.ts` ramenant `studio.svelte.ts` sous les 45 Ko + correction du calcul dynamique `liveWorkLoop` pendant la lecture.
5. **Bug `<video muted={studio.montageSoloMuted}>` (`StudioPreviewStage.svelte`) :** écrasait le muet par piste (`track.muted`) et `source_audio_muted_clip_ids` à chaque re-render Svelte. Corrigé par `isVideoLayerMuted(layer)` déclaratif + impératif.
6. **Bug `slow_zoom` (`StudioPreviewStage.svelte`) :** utilisait `studio.durationUs` au lieu de `layer.durationUs`. Corrigé.
7. **Surcharge 60 fps sur `audioEngine.sync` (`StudioPreviewStage.svelte`) :** le `$effect` reconstruisait les specs et réappliquait le gain master 60 fois/sec pendant la lecture. Isolé en `$derived` + `untrack(() => studio.playheadUs)` déclenché uniquement sur changement réel (play/pause, édition, vitesse, `playbackSeekNonce`).
8. **Finition & code mort :** suppression de ~100 lignes de code mort dans `StudioPreviewStage.svelte`, correction `globalCompositeOperation = 'source-over'` (au lieu de `'normal'` invalide en Canvas 2D), positions/styles complets des graphiques et quiz dans `renderCompositeFrameToPng`, format `HH:MM:SS.ff` >= 1 h, auto-focus de la saisie timecode (`use:focusSelect`), et séparation des badges `.stage-loading-pill` (gauche) / `.stage-quality-badge` (droite).
