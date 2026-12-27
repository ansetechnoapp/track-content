# LOT-FS4-SPEC — 35ᵉ Skill Global `frame_design_parallax_studio` (0 € · Gemini Free Vision + Google Flow CEF), Verrous `verifier.rs` & Passe Unique de Vérification Globale (FS1 → FS4)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-19 (Révision v3 — **0 € · Zéro IA Locale · API Gemini Free Vision + Google Flow CEF**)  
**Plan parent :** `native/track-content-desktop/docs/frame-design-evolution/MASTER-PLAN.md`  
**Rapport consolidé obligatoire :** `native/track-content-desktop/docs/frame-design-evolution/LOT-FS1234-REPORT.md`

---

## 0. Inventaire Exact des Fichiers (Vague 4 — FS4)

### Nouveaux fichiers à créer (2)
1. `native/track-content-desktop/resources/editing-studio/video-skills/frame_design_parallax_studio.json` *(métadonnées complètes FR, `not_when_fr`, `entry_command: "editing-studio frame-studio probe"`)*
2. `native/track-content-desktop/resources/editing-studio/video-skills/frame_design_parallax_studio.md` *(guide autonome >= 1 600 octets détaillant la procédure **0 € & Zéro IA Locale** : `probe` → `open --timecode <t>` → `decompose` (`gemini_vision_free` pour analyse spatiale gratuite + génération prompts sur mesure, **`google_flow_cef` + `import-layers`** pour Nano Banana 3 gratuit dans le Navigateur CEF, ou `native_rust` hors-ligne) → `patch` avec ancres sémantiques & 6 composants `ChannelDna` → `inspect --parallax-test-grid` → `materialize --as-subproject`)*

### Fichiers existants à modifier (5 — modifications chirurgicales, 0 modification de `Build-DesktopPackage.ps1`)
1. `native/track-content-desktop/src/editing_studio/video_montage_skills.rs` *(embarquer `SKILL_FRAME_DESIGN_PARALLAX_JSON` / `SKILL_FRAME_DESIGN_PARALLAX_MD` dans `video_montage_skills_catalog()` — la section `video_montage` passe de 9 à **10**, total global de 34 à **35**)*
2. `native/track-content-desktop/src/active_planner/verifier/quality.rs` *(ajouter les 2 vérificateurs déterministes non-contournables §2 ci-dessous + 2 tests unitaires)*
3. `native/track-content-desktop/src/agent_registry/tests.rs` *(mettre à jour le contrat de couverture pour inclure les **10 commandes** `cli.editing_studio.frame_studio.*` et le nouveau total **35 skills** dont `video_montage = 10`)*
4. `native/track-content-desktop/src/editing_studio/skill_catalog.rs` *(mettre à jour les compteurs de tests `34 -> 35` / `video_montage 9 -> 10` si applicables)*
5. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer les nouveaux modules Rust `frame_studio/*`, `studio_frame_studio.rs`, `catalog_cli_frame_studio.rs` et UI v2 `frameDesignStore.svelte.ts`, `frame-design/*`, `frame-design.css` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## 1. Contenu du 35ᵉ Skill Global `frame_design_parallax_studio`

- **ID :** `frame_design_parallax_studio`
- **Section :** `video_montage`
- **Nom FR :** `Frame & Design : Retouche Instant t & Parallaxe 2.5D`
- **Déclencheurs (`use_when_fr`) :** plan héros (Hook 0–30 s, ouverture d'acte, démonstration documentaire), scène multi-calques ou image plate à transformer en plan parallaxe 2.5D sans bords noirs à **0 € et sans IA locale** (API Gemini Free Tier Vision + Google Flow CEF Nano Banana 3 ou Pur Rust), retrait d'élément gênant, placement d'un titre ou d'un composant `ChannelDna` derrière un sujet.
- **Anti-déclencheurs (`not_when_fr`) :** coupe simple de rushs parlés (`jump_cut_silence`), montage B-roll brut sans séparation de plans (`broll_insert`), export de miniature seule sans parallaxe timeline (`thumbnail_studio_subject_cutout`).
- **Commande d'entrée (`entry_command`) :** `editing-studio frame-studio probe`.
- **Procédure canonique dans `.md` :**
  1. `editing-studio frame-studio probe` (`zeroLocalAi: true`, `zeroCostPolicy: true`, `geminiVisionFreeReady`, `googleFlowCefReady: true`)
  2. `editing-studio frame-studio open --timecode <t>` (fige l'instant `t` ou ouvre une image cible)
  3. Stratégies **0 € / Zéro IA Locale** :
     - **`gemini_vision_free`** (API Gemini gratuite `gemini-3.8-flash` : analyse spatiale, boîtes sujets, `zDepth` et prompts Google Flow CEF sur mesure),
     - **`google_flow_cef`** + **`import-layers`** (Nano Banana 3 gratuit dans le Navigateur CEF intégré pour *clean plate* + calques RGBA haute fidélité),
     - **`native_rust`** (hors-ligne instantané : chroma wand, masque boîte/polygone, gomme diffusion pur Rust).
     *(Note : ne jamais activer `allow_paid_image_api` sans accord explicite de l'utilisateur — protégé par `BILLING_REQUIRED_BLOCKED`.)*
  4. `editing-studio frame-studio patch <ops.json> --dry-run` puis sans `--dry-run` (ancres `behind_subject`, 6 composants `ChannelDna`, `chroma_cutout_layer` / `remove_zone_inpaint`)
  5. `editing-studio frame-studio inspect <doc-id> --parallax-test-grid` (**OBLIGATOIRE** : vérifier visuellement les 3 angles Gauche · Centre · Droite, `overscan_safe == true` et `exposed_border_ratio <= 0.005`)
  6. `editing-studio frame-studio materialize <req.json>` (`as_subproject: true`, `camera_preset: "parallax_push_in"` ou `"rack_focus_subject"`).

---

## 2. Deux Verrous Déterministes Non-Contournables (`active_planner/verifier/quality.rs`)

1. **`"min_frame_studio_parallax_shots"`** : compte dans SQLite `studio_frame_documents` les documents du projet ayant `materialized_count >= 1 AND parallax_grid_verified = 1 AND overscan_safe = 1`.
2. **`"frame_studio_zero_uninspected_materializations"`** : passe strictement si aucun document matérialisé n'a `parallax_grid_verified = 0 OR overscan_safe = 0`.

---

## 3. Passe Unique de Vérification Globale (TOUS LES LOTS FS1 + FS2 + FS3 + FS4 EN UNE FOIS)

> **Règle de vitesse locale obligatoire :** n'exécuter cette section **qu'une seule fois**, après avoir terminé le code des 4 vagues FS1, FS2, FS3 et FS4. Fermer toute instance de `track-content-desktop.exe` avant l'étape 3.3.

### Étape 3.1 — Contrôle Rapide Compilation & Types (Batch-Fix Unique)
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests` → **`0 error`**.

### Étape 3.2 — Contrôle 0 € / Zéro IA Locale, Fichiers Protégés, Tailles & Hygiène Statique
- **Zéro IA locale :** `tools/frame-decompose-onnx.py` **n'existe pas** (`Test-Path` = `False`) et aucune référence à `lama_fp32` / `depth_anything_v2` / `u2netp` dans `src/editing_studio/frame_studio/`.
- **Politique 0 € :** `gemini_image_paid` renvoie `BILLING_REQUIRED_BLOCKED` par défaut sans opt-in explicite.
- **10 fichiers protégés (`MASTER-PLAN.md` §3) : 0 octet modifié** (`git diff --name-only`).
- **0 fichier Rust > 204 800 o** ; **`src/agent_cli.rs` < 78 000 o** ; **0 fichier UI v2 source > 46 080 o** (`StudioFrameReviewView.svelte < 38 500 o`).
- **0 couleur hex/rgba codée en dur** dans `frame-design.css` et `components/studio/frame-design/*` (hors valeurs par défaut de palette utilisateur / aperçu canvas).
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new` brut**, **0 mojibake UTF-8**.

### Étape 3.3 — UNE Seule Exécution de la Porte de Maintenance Unifiée (6/6 PASS)
```powershell
powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
```
*(Exiger **6/6 PASS, `FAIL: 0, WARN: 0`**.)*

### Étape 3.4 — UN Seul Build Debug + Smoke Tests CLI Groupés
1. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
2. Exécuter les 5 smoke tests CLI sur le binaire compilé (`target/debug/track-content-desktop.exe`) :
   - `--compact editing-studio frame-studio probe` *(confirme `zeroLocalAi: true`, `zeroCostPolicy: true`, `nativeRustReady: true`, `googleFlowCefReady: true`, `geminiImageApiFreeTierAvailable: false`)*
   - `--compact editing-studio frame-studio components` *(retourne les 6 composants éditoriaux)*
   - `--compact agent search "parallax flow clean plate" --limit 5` → retourne `cli.editing_studio.frame_studio.*`
   - `--compact editing-studio skills show video_montage frame_design_parallax_studio` → retourne le 35ᵉ skill complet
   - `--compact editing-studio skills sync-agent-standard --dry-run` → confirme **35 skills** synchronisables.

### Étape 3.5 — Compte-Rendu Consolidé
Rédiger `native/track-content-desktop/docs/frame-design-evolution/LOT-FS1234-REPORT.md` contenant :
- confirmation explicite **0 € & Zéro IA locale** (`tools/frame-decompose-onnx.py` absent, `BILLING_REQUIRED_BLOCKED` vérifié),
- tableau des fichiers créés/modifiés avec leurs tailles exactes en octets,
- preuve d'intégrité des 10 fichiers protégés,
- sortie réelle de `pnpm check`, `Invoke-MaintenanceGate.ps1` (6/6 PASS), compteurs de tests exacts et des 5 smoke tests CLI.
