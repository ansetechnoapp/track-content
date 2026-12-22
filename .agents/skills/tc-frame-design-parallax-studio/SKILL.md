---
name: tc-frame-design-parallax-studio
description: "Transforme un instant t ou une image plate en scène multi-calques parallaxe 2.5D sans bords noirs à 0 EUR et sans IA locale (API Gemini Free Vision + Google Flow CEF Nano Banana 3 ou Pur Rust). Utiliser quand : Plan héros (Hook 0-30 s, ouverture d'acte, démonstration documentaire), scène multi-calques ou image plate..."
metadata:
source: track-content-desktop
section: video_montage
skill_id: frame_design_parallax_studio
entry_command: "editing-studio frame-studio probe"
---

# Frame & Design : Retouche Instant t & Parallaxe 2.5D

## Intention

Concevoir, décomposer, retoucher et matérialiser un plan parallaxe 2.5D cinématographique depuis n'importe quel instant t de la timeline sans modèle IA local.

## Quand l'utiliser

Plan héros (Hook 0-30 s, ouverture d'acte, démonstration documentaire), scène multi-calques ou image plate à transformer en plan parallaxe 2.5D sans bords noirs à 0 EUR et sans IA locale, retrait d'élément gênant, placement d'un titre ou d'un composant ChannelDna derrière un sujet.

## Quand ne pas l'utiliser

Coupe simple de rushs parlés (jump_cut_silence), montage B-roll brut sans séparation de plans (broll_insert), export de miniature seule sans parallaxe timeline (thumbnail_studio_subject_cutout).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio frame-studio probe
track-content-desktop --compact editing-studio skills show video_montage frame_design_parallax_studio
```

## Consigne agent

Utilise le skill frame_design_parallax_studio (0 EUR · Zéro IA locale) : 1) `editing-studio frame-studio probe`, 2) `open --timecode <t>`, 3) `decompose` via `gemini_vision_free`, `google_flow_cef` + `import-layers` ou `native_rust`, 4) `patch` avec ancres `behind_subject` et composants ChannelDna, 5) `inspect <doc-id> --parallax-test-grid`, 6) `materialize`.

## Procédure détaillée

# Frame & Design : Retouche Instant `t` & Parallaxe 2.5D (0 EUR · Zéro IA Locale)

Ce skill pilote l'atelier **Frame & Design** pour s'arrêter à n'importe quel instant `t` de la vidéo, décomposer l'image en calques (fond *clean plate*, sujet détouré, titres, composants `ChannelDna`), vérifier visuellement la parallaxe sur 3 angles, puis matérialiser le plan 2.5D sur la timeline — **sans installer aucune IA locale** et **en respectant la politique 0 EUR**.

## Règle d'Or (0 EUR · Zéro IA Locale)
- Aucun modèle `.onnx`, aucun worker Python d'IA locale.
- Ne **jamais** activer `allowPaidImageApi: true` sans accord explicite de l'utilisateur (`gemini_image_paid` est bloqué par défaut avec `BILLING_REQUIRED_BLOCKED`).
- Utiliser exclusivement les 3 voies gratuites :
  1. **`gemini_vision_free`** : analyse spatiale gratuite via API Gemini `v1beta` (`gemini-3.8-flash` / `gemini-3.5-flash-lite`) pour obtenir la boîte sujet, la profondeur `zDepth`, la zone sûre pour le titre et des prompts sur mesure.
  2. **`google_flow_cef` + `import-layers`** : génération gratuite de *clean plate* et calques RGBA dans **Google Flow (Nano Banana 3)** via le navigateur CEF intégré, puis réimport en 1 clic.
  3. **`native_rust`** : découpage hors-ligne instantané (baguette chroma, masque boîte/polygone, gomme par diffusion multi-passes pur Rust sans trou noir).

## Procédure Canonique
1. **Sonder le runtime :**
   `track-content-desktop --compact editing-studio frame-studio probe`
   Vérifier `zeroLocalAi: true`, `zeroCostPolicy: true`, `googleFlowCefReady: true`.
2. **Ouvrir l'instant `t` :**
   `track-content-desktop --compact editing-studio frame-studio open --timecode <t> [--source <png>]`
3. **Décomposer la scène :**
   `track-content-desktop --compact editing-studio frame-studio decompose <req.json>`
   Si `google_flow_cef` est utilisé, suivre `flow-handoff-prompt.json` puis exécuter :
   `track-content-desktop --compact editing-studio frame-studio import-layers <import.json>`
4. **Composer & enrichir (ancres sémantiques + 6 composants `ChannelDna`) :**
   `track-content-desktop --compact editing-studio frame-studio components`
   `track-content-desktop --compact editing-studio frame-studio patch <ops.json> --dry-run`
   Puis réexécuter sans `--dry-run`. Utiliser `placement: "behind_subject"` pour glisser un titre derrière le sujet.
5. **Inspecter la parallaxe 3 angles (OBLIGATOIRE) :**
   `track-content-desktop --compact editing-studio frame-studio inspect <doc-id> --parallax-test-grid`
   Exiger `parallaxGridVerified: true`, `overscanSafe: true` et `exposedBorderRatio <= 0.005`.
6. **Matérialiser en plan parallaxe 2.5D :**
   `track-content-desktop --compact editing-studio frame-studio materialize <req.json>`
   Utiliser `asSubproject: true` et un `cameraPreset` adapté (`parallax_push_in`, `parallax_drift_lr`, `rack_focus_subject`, `dramatic_reveal`).
