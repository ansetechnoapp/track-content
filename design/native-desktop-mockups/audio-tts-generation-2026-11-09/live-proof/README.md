# Preuve live de la modale TTS — 9 novembre 2026

Ces captures viennent d'une fenêtre native Track Content Desktop réellement ouverte sur **L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile**. Elles sortent du framebuffer egui de l'exécutable debug lancé sans argument de diagnostic. Elles ne proviennent ni d'une maquette ni du harnais `--gui-snapshot`.

## Origine vérifiable

- Exécutable lancé sans argument de diagnostic : `native/track-content-desktop/target/debug/track-content-desktop.exe`.
- SHA-256 de l'exécutable : `bf0a39ecc3a3d73aaa6066f124a061af97afe742f9531dea99cf42b31987a6e9`.
- Session Desktop : `fd585c79-fb8e-419e-8244-4d156ac0e75b` (PID `13120`).
- Projet : `projet-93c33ff9-7199-4c6b-9bac-4342b2502069` · vue `audio_workbench` · destination `editing-studio`.
- Viewport déclaré par le reçu : `1280 × 820`, `pixels_per_point = 1`, donc 1 pixel PNG = 1 point egui.
- Chaque capture a été demandée avec `node agent-control.mjs snapshot`; le reçu indique `scope=egui_framebuffer`, les dimensions et l'empreinte ci-dessous.
- Chaque clic et chaque touche ont été injectés par `agent-control.mjs call` (`action: input`, `expected_destination: editing-studio`) et ont rendu `disposition: delivered_to_native_ui`.
- Les PNG du dossier sont des copies octet pour octet des fichiers d'origine; leurs SHA-256 ont été comparés aux sources.

## Captures

| État visible | Capture | SHA-256 du PNG |
|---|---|---|
| Modale ouverte, scrim noir translucide sur toute la fenêtre | [live-modal-open.png](live-modal-open.png) | `2bda1f000406644613b7a60d6a252ded32d0c9c938204b70a8810763061cc66f` |
| Modale fermée par un clic réel sur l'arrière-plan | [live-modal-closed.png](live-modal-closed.png) | `bb7afa186172380f7da0abf996fd39aa9a4cdc4c25357301f94ff1d73806f9ca` |
| Même zone hors panneau, avant/après, mesurée ci-dessous | [live-backdrop-dim-compare.png](live-backdrop-dim-compare.png) | `41fa54608d7da27fdd8751ac045d1fb669561706d1418b27d492eb2ccadf539e` |

## Effet réellement constaté sur la fenêtre

Quatre gestes distincts, envoyés un par un pendant que la modale était ouverte :

| Geste | Coordonnées egui | `audio_tts_modal_open` renvoyé par le reçu |
|---|---|---|
| Clic sur l'arrière-plan noir, hors du panneau | `(200, 400)` | `true → false` (la modale se ferme) |
| Clic à l'intérieur du panneau | `(640, 430)` | `true → true` (la modale reste ouverte) |
| Touche `Escape` | — | `true → false` |
| Clic sur le bouton `×` de l'en-tête | `(888, 108)` | `true → false` |

Le clic sur l'arrière-plan ne traverse pas : `view` reste `audio_workbench` et aucun panneau derrière n'est activé.

## L'arrière-plan est bien un noir transparent mesuré

Luminance moyenne (Rec. 709) de trois régions **extérieures au panneau**, même pixel à même position, entre la capture ouverte et la capture fermée :

| Région | Boîte `(x0, y0, x1, y1)` | Ouverte | Fermée | Ratio ouvert/fermé |
|---|---|---|---|---|
| Barre latérale gauche | `(0, 130, 340, 690)` | 14.44 | 29.95 | 0.4820 |
| Bandeau d'onglets en haut à gauche | `(0, 40, 340, 105)` | 62.19 | 128.89 | 0.4825 |
| Zone à droite du panneau | `(950, 300, 1270, 690)` | 123.00 | 255.00 | 0.4824 |

Un voile noir d'alpha `a` laisse passer exactement `1 − a/255` de la luminance. Pour `a = 132`, `1 − 132/255 = 0.4824`. Les trois régions tombent sur cette valeur à ±0.0004 près : le scrim est bien `Color32::from_black_alpha(132)` (jeton `BACKDROP` du thème), étendu à tout le `content_rect`, et non un simple cadrage sombre.

## Vérification hors fenêtre

`cargo test --bin track-content-desktop editing_studio_audio_ui::tts_generation::tests` :

- `backdrop_click_closes_modal_without_clicking_content_behind_it` — ok. Une `Area` de test placée derrière la modale compte ses clics : `0` clic reçu alors que la modale se ferme.
- `escape_closes_modal` — ok.

## Défaut corrigé grâce à la capture live

La première version de l'en-tête affichait `✕` (U+2715). La capture live a révélé un glyphe manquant (un carré vide) : `native/track-content-desktop/src/app/editing_studio_theme.rs:157` charge Segoe UI comme police principale, et `segoeui.ttf` ne couvre pas U+2715 (vérifié dans sa `cmap`), seulement U+00D7. L'en-tête utilise donc `×`, déjà employé pour les fermetures dans `editing_studio_ab_ui.rs:287` et `media_viewer_ui.rs:126`. La capture ci-dessus est celle de la version corrigée.

## Après la capture

Le seul changement de source postérieur aux captures est le retrait d'un fixture de diagnostic `TRACK_GUI_AUDIO_TTS_MODAL` (`app_state.rs`, branche `--gui-snapshot editing-studio-audio`, et son transfert dans `packaging/test-gui-snapshots.mjs`). La preuve ayant été produite par le canal agent live, ce fixture était inutilisé ; il est hors du chemin de la modale et ne peut pas en modifier le rendu. L'empreinte `bf0a39ec…` ci-dessus reste celle de l'exécutable qui a produit ces deux PNG, et l'arbre final est validé par `cargo check` (avec et sans `gui-diagnostics`) plus les deux tests ci-dessus.

## Limite

La capture décrit le framebuffer egui. Le contenu des fenêtres enfants CEF/WebView2 n'y est pas inclus et ne sert pas de preuve ici.
