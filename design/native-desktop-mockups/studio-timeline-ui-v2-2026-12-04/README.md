# Timeline UI v2 — fiche de parité — 4 décembre 2026

## Statut et portée

Fiche de travail pour le portage de `EditingStudioView::Timeline` vers UI v2. La cible est la parité stricte avec l’implémentation EGUI, pas une nouvelle composition d’écran. Le mode `Montage vidéo` est inclus uniquement pour partager la hauteur de la timeline et le panneau **PAUSES DU CLIP**. L’implémentation et les contrôles de code sont faits; les captures UI v2 en fenêtre native et le parcours fonctionnel restent à vérifier.

La tâche principale est de monter une composition depuis la timeline multipiste : entrer dans **Timeline**, garder le lecteur libre de panneaux latéraux, puis ouvrir seulement le panneau requis. La récupération après coupe reste `Ctrl+Z`.

## Preuves avant implémentation

- `src/app/editing_studio_editor_ui.rs` route `EditingStudioView::Timeline` vers `composition_editor_ui(..., true, ...)`.
- `src/app/editing_studio_composition_ui.rs` fixe la hauteur Timeline à `52 %`, bornée à `248..540 pt`; Montage vidéo utilise `42 %`, `233..480 pt`. `workspace.timeline_height_override` et la poignée EGUI sont partagés.
- `EditingStudioUiState` dérive `Default`, donc `timeline_workspace_panel_open` et `timeline_inspector_panel_open` valent `false`. La fixture diagnostique Timeline les ouvre explicitement. Le contrôle `TRACK_GUI_TIMELINE_PANELS=closed` ajouté à cette fixture permet de capturer le vrai état par défaut sans altérer la valeur par défaut du produit.
- `src/app/panel_resize.rs` fixe les ratios Timeline à `0.34` pour Médias et `0.31` pour Inspecteur, les bornes latérales à `260..720 pt`, l’aperçu central minimum à `320 pt`, et les séparateurs à `4 pt`. Le ratio `.24` proposé dans le plan n’est pas celui du code EGUI.
- `src/app/editing_studio_composition_ui/panel_menu.rs` définit exactement l’ordre **Médias, Texte, Calques, Skills, Templates, Inspecteur, Bibliothèque**. Bibliothèque est un tiroir indépendant; Inspecteur est un tiroir droit.
- `src/app/editing_studio_pause_ui.rs` analyse Audio et Vidéo, vérifie la source et les conflits de piste/séquence/traitement, puis applique des `TimelineEdit::RemoveRanges`. L’appelant de l’inspecteur exclut actuellement `InspectorKind::Video`; cette incohérence avec la demande doit être corrigée pour activer le panneau pour les deux types.
- L’EGUI affiche les timecodes en `MM:SS.mmm` (et heures au besoin), pas en `MM:SS.ff` comme le plan le suggère. Conserver le format réellement affiché.

Le binaire diagnostique post-build a été compilé avec `gui-diagnostics` et une pile Windows de 8 MiB. Les captures 1920 × 1080 ont été prises sous un profil `%TEMP%` isolé. Elles utilisent le projet `gui-fixture`, des métadonnées synthétiques et des médias manquants; elles prouvent la disposition et les libellés, pas la lecture média, la persistance réelle, ni l’usage dans un projet utilisateur.

### Captures cible et références

Les quatre PNG `mockup-*` ci-dessous sont annotés visiblement comme synthétiques. Les deux états Timeline sont des captures framebuffer EGUI du binaire diagnostique correspondant; pour cette migration 1:1, ils servent de cible visuelle et non de preuve de rendu UI v2.

- [Timeline — état par défaut, tiroirs fermés](./reference-egui-2026-12-04/mockup-target-timeline-default.png) — capture brute : [timeline-default-1920x1080.png](./reference-egui-2026-12-04/timeline-default-1920x1080.png).
- [Timeline — Inspecteur Audio et PAUSES DU CLIP](./reference-egui-2026-12-04/mockup-target-timeline-audio-pauses.png) — capture brute : [timeline-audio-pauses-1920x1080.png](./reference-egui-2026-12-04/timeline-audio-pauses-1920x1080.png).
- [Timeline — mode compact, Aperçu sélectionné](./reference-egui-2026-12-04/timeline-compact-980x680/editing-studio-timeline.png) — capture framebuffer diagnostique EGUI à 980 × 680 pt; fixture synthétique sans média utilisateur. `snapshots.json` conserve le SHA-256 du binaire et de l’image.
- [Montage vidéo — référence EGUI](./reference-egui-2026-12-04/mockup-reference-montage-default.png) — capture brute : [montage-default-1920x1080.png](./reference-egui-2026-12-04/montage-default-1920x1080.png).
- [Menu Panneaux — référence des libellés](./reference-egui-2026-12-04/mockup-menu-labels-reference.png). Le contenu et l’ordre sont vérifiés dans `panel_menu.rs`; l’apparence de ce rendu conceptuel n’est pas normative.
- L’état Timeline avec les deux panneaux ouverts est conservé dans [timeline-panels-open-1920x1080.png](./reference-egui-2026-12-04/timeline-panels-open-1920x1080.png); la fixture les ouvre volontairement.

Les trois images `proposal-timeline-*.png` présentes à la racine de ce dossier sont conservées comme explorations antérieures. Elles comportent un shell et des données fictives qui ne correspondent pas à la capture native vérifiée; ne pas les traiter comme une référence de fidélité.

## Contrat UI v2

### Timeline

- Router `app.studioView === 'timeline'` vers `StudioMontageView` en mode `timeline`; réutiliser le composant, ne pas dupliquer l’éditeur.
- À l’entrée, tiroirs Médias et Inspecteur fermés; lecteur pleine largeur dans la zone disponible. Les tiroirs ne s’ouvrent qu’à la demande.
- Hauteur automatique de timeline `52 %`, bornes `248..540 px`; la poignée entre lecteur et timeline ajuste cette hauteur.
- Avec un ou deux tiroirs ouverts, conserver un aperçu central d’au moins `320 px`; largeur des tiroirs `260..720 px`, ratios EGUI `0.34` / `0.31`, poignées verticales distinctes.
- Le menu de transport `Panneaux` n’apparaît que dans Timeline. Les entrées Médias/Texte/Calques/Skills/Templates basculent le tiroir gauche; Inspecteur bascule le tiroir droit; Bibliothèque conserve son tiroir dédié.
- L’aperçu agrandi est une modale distincte du plein écran natif. Le plein écran natif doit avoir son propre état et son propre retour/Escape.

### Montage vidéo et pauses

- Montage vidéo conserve ses panneaux existants et sa hauteur automatique `42 %`, bornes `233..480 px`; réutiliser le même override de hauteur que Timeline.
- Le panneau PAUSES DU CLIP doit apparaître dans Timeline et Montage vidéo pour un clip audio ou vidéo sélectionné. Les réglages initiaux sont `−36 dB`, `0,60 s`, `0,12 s`; limites respectives `−60..−6 dB`, `0,20..5,0 s`, `0..0,50 s`.
- L’analyse et la vérification d’empreinte source s’exécutent hors du thread HTTP. La progression, l’annulation, la revue des plages, le seek de pré-écoute et l’application en ripple doivent rester explicites. Une sélection couvrant tout le clip demande confirmation; les erreurs piste verrouillée, séquence narrative et traitement audio incompatible sont affichées, jamais remplacées par un succès.
- L’application crée un point d’annulation unique avant `RemoveRanges`; `Ctrl+Z` restaure la composition.

### Habillage et accessibilité

- Préserver les marges extérieures symétriques du shell (12 pt gauche/droite); aucune colonne, poignée ou timeline collée au bord de fenêtre.
- Conserver les libellés français EGUI et le format `MM:SS.mmm`. Les données de toutes les images de cette fiche sont synthétiques.
- Les contrôles de redimensionnement ont un rôle de séparateur, un libellé accessible et une zone de saisie utilisable au clavier si le pattern UI v2 existant le permet.

## Évaluation visuelle

Comparaison source ↔ capture effectuée pour Timeline par défaut, Timeline avec les deux panneaux, Timeline compacte et Timeline avec l’Inspecteur Audio. Les dispositions capturées concordent avec les ratios/bornes EGUI; l’état par défaut concorde avec `EditingStudioUiState::default()` une fois l’override diagnostique supprimé. La capture Montage a les panneaux EGUI existants et la timeline basse; la carte Pauses n’y est pas visible dans cette capture. Le code UI v2 l’inclut désormais dans l’inspecteur Audio/Vidéo, mais son rendu Montage n’a pas encore été capturé.

## État de l’implémentation et des validations

- `App.svelte` route Timeline vers `StudioMontageView` en mode dédié. Le composant reprend les ratios EGUI `0.34` / `0.31`, les colonnes optionnelles, la sélection compacte sous 980 px, la hauteur réglable partagée (avec le plafond dynamique EGUI lorsque l’espace vertical est faible) et le séparateur clavier/souris.
- Le menu de transport reprend les sept entrées `panel_menu.rs`; Bibliothèque reste indépendante. L’aperçu agrandi et le plein écran natif ont des états/actions distincts.
- `PAUSES DU CLIP` est rendu pour Audio et Vidéo, avec contexte source, états muet, plages, pré-écoute, blocages, confirmation plein clip et application groupée. Les RPC asynchrones réutilisent l’analyse SHA-256/FFmpeg et `RemoveRanges`; une erreur d’application restaure un état réessayable.
- Validations de code : `pnpm check` (0 erreur, 41 avertissements dans 11 fichiers), `pnpm build` (réussi); `cargo check --locked ... --tests --jobs 2` (réussi, deux avertissements `dead_code`); filtre `ui_bridge` (**19 réussis**) et bornes `silence_analysis_params_enforce_supported_bounds` (**1 réussi**).
- **Non vérifié visuellement :** `agent-control.mjs status` ne détectait aucune fenêtre Desktop; l’activation Computer Use n’était pas disponible en session sans surveillance. Aucune capture de la fenêtre UI v2/WebView2, aucun parcours réel de détection ni test `Ctrl+Z` n’est donc revendiqué. La revue finale doit comparer les mêmes états et viewports au baseline EGUI, puis tester le média synthétique dans un profil isolé.
