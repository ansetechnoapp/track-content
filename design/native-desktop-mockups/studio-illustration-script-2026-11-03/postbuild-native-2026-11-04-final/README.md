# Visuels du script — preuves diagnostiques post-build — 4 novembre 2026

## Build

Le binaire `track-content-desktop-agent-update` a été compilé avec `gui-diagnostics`, `--locked` et `--offline`, sous le verrou `cargo-target:native-track-content-desktop`. `cargo check` et `cargo build` passent. Le build signale trois avertissements hors de cette vue : `video_insert_start` inutilisé dans `composition_editor.rs`, `Component::start` inutilisée dans `flow_browser/embed.rs`, et deux méthodes `Database` inutilisées dans `storage.rs`.

SHA-256 du binaire diagnostique copié dans `target/script-visuals-diagnostic-2026-11-04-final/TrackContentDesktop.exe` : `eee035bf19ab7cb07495813ebb6adb4af9879867364698ff904f324b33625f4e`.

## Captures inspectées

| Vue | Capture | Manifeste | SHA-256 du PNG |
|---|---|---|---|
| Large, viewport demandé 1920 × 1028 | [Visuels du script](large/editing-studio-script-visuals.png) | [JSON](large/snapshots.json) | `2c537a4084eb5c0974aceb7cc875566177a272b2c159909b0153c1f279307fff` |
| Compact, viewport demandé 980 × 780 | [Timeline dédiée](compact/editing-studio-script-visuals-compact.png) | [JSON](compact/snapshots.json) | `fa0a0e17a1a91d2cd3233bdb96434b01cc6cf965cbd1f6217838cd3c2a0c0435` |

La capture large montre les onglets locaux **Script**, **Recherche** et **Timeline dédiée**, avec Script sélectionné. Le contenu du formulaire dépasse le viewport; le Studio l’enveloppe dans une zone verticale défilante (`editing_studio_editor_ui.rs`, branche `ScriptVisuals`). La capture compacte montre l’onglet **Timeline dédiée** et ses quatre lignes séparées : Passages, Voix repère, Visuels et À explorer. Le texte d’un passage peut être tronqué dans sa barre; le code propose le texte et la plage complets au survol, sans que ce geste soit qualifié par l’image.

## Portée et limites

Les deux rendus proviennent d’une fixture synthétique en mémoire : aucun script, média ou montage de l’utilisateur n’est utilisé. Les manifestes indiquent `fixtureRevisionUnchanged: true`, `visualInspectionComplete: true`, `actionParityTested: false`, `humanApprovalTested: false` et `releasePackageTested: false`.

L’inspection confirme les pixels du framebuffer egui à ces deux tailles et les contrôles visibles. Elle ne valide pas les gestes de défilement, clics, focus clavier, persistance après relance, lecture de média, pixels WebView2/CEF ou le paquet release. Aucun test automatisé n’a été exécuté.
