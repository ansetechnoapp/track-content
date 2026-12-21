# UX6-FINAL-REPORT — Bilan Consolidé (Lots UX6-1 → UX6-4)

- **Date :** 2026-12-21
- **Statut global :** **PASS** (`Invoke-MaintenanceGate.ps1` : **6/6 PASS**, `FAIL: 0`, `WARN: 0`)
- **Durée Gate complet :** `962.2s` (`Cargo jobs: 8`, 100 % des cœurs logiques)
- **Compilation binaire final :** `BUILD_EXIT=0` (`dev` profile, `3m 49s`)
- **Smoke checks CLI (`--compact`) :** `browser cdp` (`EXIT=0`), `agent search "session" --limit 5` (`EXIT=0`)

---

## 1. Intégrité des fichiers protégés & Hygiène statique

### Fichiers protégés (`git diff --name-only` working tree)
Aucun des 7 périmètres protégés n'a été modifié dans l'arbre de travail :
- `native/track-content-desktop/Cargo.toml` — inchangé (changement indexé préexistant `M  ` conservé tel quel)
- `native/track-content-desktop/Cargo.lock` — inchangé (changement indexé préexistant `M  ` conservé tel quel)
- `native/track-content-desktop/resources/ui-v2/package.json` — inchangé
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml` — inchangé
- `native/track-content-desktop/src/storage/mod.rs` — inchangé (ajout indexé préexistant `A  ` conservé tel quel)
- `native/track-content-desktop/browser-runtime/**` — inchangé (changements indexés préexistants `M  ` conservés tels quels)
- `scripts/bridge-watch.ps1` — inchangé (changement indexé préexistant `M  ` conservé tel quel)

Résultat de contrôle : `WORKING_TREE_PROTECTED_DIFF=EMPTY (0 modified)`.

### Garde-fous statiques
- **Nouveaux `#[allow(dead_code)]` / `std::process::Command::new` :** `0` (`BAD_RS_ADDITIONS=0`)
- **Couleurs codées en dur (`#hex` / `rgba(`) dans `timeline-canvas-profiles.css` :** `0`
- **Couleurs codées en dur (`#hex` / `rgba(`) dans `navigator-workspace.css` :** `0`
- **Mojibake UTF-8 sur les fichiers créés/modifiés :** `0` (`MOJIBAKE=0`)
- **Fichiers Rust ≥ 200 Ko (`204 800 o`) :** `0`
- **Fichiers UI v2 `src/` ≥ 45 Ko (`46 080 o`) :** `0`
- **Plafonds PERF-3 :**
  - `StudioTimelineStrip.svelte` : **24 502 o** / 24 576 o (`OK`)
  - `TimelineTracksArea.svelte` : **11 654 o** / 12 288 o (`OK`)
  - `AudioTimeline.svelte` : **13 402 o** / 14 336 o (`OK`)
  - `VisualsTimeline.svelte` : **12 928 o** / 14 336 o (`OK`)
  - `TextAudioTimeline.svelte` : **11 958 o** / 12 288 o (`OK`)
  - `videoReviewStore.svelte.ts` : **26 738 o** / 28 672 o (`OK`)

---

## 2. Tableau complet des fichiers créés et modifiés par lot

### Lot UX6-1 — Navigateur CEF façon Zen & Sessions CRUD

| Statut | Fichier | Taille (octets) |
| :--- | :--- | ---: |
| Créé | `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorRail.svelte` | 19 991 |
| Créé | `native/track-content-desktop/resources/ui-v2/src/styles/navigator-workspace.css` | 18 649 |
| Modifié | `native/track-content-desktop/src/sites/browser_sessions.rs` | 12 037 |
| Modifié | `native/track-content-desktop/src/sites/browser_tabs.rs` | 13 202 |
| Modifié | `native/track-content-desktop/src/sites/bookmarks.rs` | 53 015 |
| Modifié | `native/track-content-desktop/src/sites/flow_browser.rs` | 133 192 |
| Modifié | `native/track-content-desktop/src/sites/flow_browser/session_worker.rs` | 20 893 |
| Modifié | `native/track-content-desktop/src/sites/flow_browser/status.rs` | 6 687 |
| Modifié | `native/track-content-desktop/src/sites/media_helpers.rs` | 99 963 |
| Modifié | `native/track-content-desktop/src/ui_bridge/browser.rs` | 3 354 |
| Modifié | `native/track-content-desktop/src/ui_bridge/handlers/browser_dispatch.rs` | 10 694 |
| Modifié | `native/track-content-desktop/src/ui_v2/mod.rs` | 27 886 |
| Modifié | `native/track-content-desktop/src/agent_registry/catalog_cli.rs` | 31 624 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` | 32 984 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` | 32 368 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/lib/browser.svelte.ts` | 5 953 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` | 15 403 |

*(Correction de compilation appliquée lors de la passe finale : `browser_tabs.rs:196` — calcul de `clamped_active` avant de déplacer `deduped`, `E0382`.)*

### Lot UX6-2 — SSOT `Montage ↔ Texte ↔ Audio ↔ Visuels` & Waveforms

| Statut | Fichier | Taille (octets) |
| :--- | :--- | ---: |
| Créé | `native/track-content-desktop/src/editing_studio/passage_sync.rs` | 11 302 |
| Modifié | `native/track-content-desktop/src/editing_studio/mod.rs` | 15 231 |
| Modifié | `native/track-content-desktop/src/ui_bridge/studio_text_audio.rs` | 20 160 |
| Modifié | `native/track-content-desktop/src/ui_bridge/studio_audio.rs` | 44 353 |
| Modifié | `native/track-content-desktop/src/ui_bridge/studio_visuals.rs` | 26 647 |
| Modifié | `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` | 23 840 |
| Modifié | `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` | 50 384 |
| Modifié | `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` | 30 702 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/lib/visualsTypes.ts` | 4 023 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/lib/visualsStore.svelte.ts` | 14 464 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` | 28 695 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextScriptTab.svelte` | 13 548 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/studioTimelineStripLogic.ts` | 16 448 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/audioWaveformFast.ts` | 4 002 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/audioTimelineAdapter.ts` | 11 189 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineMediaVisuals.ts` | 7 931 |

*(Correction de compilation appliquée lors de la passe finale : `passage_sync.rs:110-145` — ajout des champs `start_char` et `end_char` sur `ScriptVisualWordCue`, `E0063`.)*

### Lot UX6-3 — Zéro faux état vide & Cohérence `Agents & Production`

| Statut | Fichier | Taille (octets) |
| :--- | :--- | ---: |
| Modifié | `native/track-content-desktop/src/ui_bridge/home.rs` | 14 810 |
| Modifié | `native/track-content-desktop/src/ui_bridge/workspace_data.rs` | 27 977 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/AsyncView.svelte` | 4 233 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/App.svelte` | 14 849 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/lib/creatorsRadar.svelte.ts` | 16 906 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/production/CreatorsRadarView.svelte` | 12 248 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/styles/creators-radar.css` | 10 358 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/TabSkills.svelte` | 22 492 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/lib/textAudio.svelte.ts` | 25 647 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/screens/home/HomeScreen.svelte` | 8 815 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/screens/home/home.css` | 7 794 |

*(Correction Svelte appliquée lors de la passe finale : `AsyncView.svelte` — remplacement des captures locales initiales par `$derived` pour éliminer les 4 warnings `state_referenced_locally`.)*
*(Les tailles de `lib/types.ts` (32 984 o) et `TextScriptTab.svelte` (13 548 o), également modifiés dans ce lot, figurent dans les tableaux UX6-1 et UX6-2.)*

### Lot UX6-4 — Finitions visuelles Studio (`Audio`, `Texte`, `Visuels`)

| Statut | Fichier | Taille (octets) |
| :--- | :--- | ---: |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` | 16 601 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte` | 12 786 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview.css` | 11 229 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioLeftPanel.svelte` | 2 858 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioVoiceGeneratorTab.svelte` | 21 240 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioSourcesTab.svelte` | 13 644 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/VoiceTakeBinPanel.svelte` | 20 702 |
| Modifié | `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextCreativeSystemSection.svelte` | 12 092 |

*(La taille de `src/ui_bridge/studio_text_audio.rs` (20 160 o), également modifié dans ce lot, figure dans le tableau UX6-2.)*

---

## 3. Résultats exacts de `Invoke-MaintenanceGate.ps1`

Exécution complète sans `-SkipTests` (`native/track-content-desktop/docs/maintenance-gate-report.md`, `2026-12-21 11:17:39`) :

| Gate | Statut | Durée | Résultat |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 7.7s | No residual artifacts or non-ASCII `.ps1` issues. |
| 2. Modularity Budget | **PASS** | 0.4s | Rust >200KB: `0` \| Rust 100-200KB: `15` \| UI v2 >45KB: `0` |
| 3. Cargo Check | **PASS** | 0.0s | `0` compile errors (`--workspace --bins --tests`). |
| 4. Cargo Clippy (`-D warnings`) | **PASS** | 112.5s | `0` Clippy warnings / `0` errors (`--workspace --bins --tests`). |
| 5. Cargo Test | **PASS** | 723.6s | **2 113 passed; 0 failed; 5 ignored** (`265` + `121` + `1 032` + `344` + `344` + `7`). |
| 6. UI v2 (`pnpm check & build`) | **PASS** | 117.9s | `0` `svelte-check` errors (3 warnings a11y préexistants hors UX6), `dist` reconstruit (`entry: 77 KB` / limite `205 KB`, `largest: 156.2 KB`, `total: 2410.9 KB`, `125` assets). |

**Total :** **PASS (`FAIL: 0`, `WARN: 0`)**.

---

## 4. Build final & Smoke checks CLI

- `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` → **`BUILD_EXIT=0`** (`3m 49s`)
- `target/debug/track-content-desktop.exe --compact browser cdp` → **`SMOKE1_EXIT=0`**
- `target/debug/track-content-desktop.exe --compact agent search "session" --limit 5` → **`SMOKE2_EXIT=0`**

---

## 5. Couverture comportementale par tests unitaires

- **Sessions CRUD (`browser_sessions` / `browser_tabs` / `session_worker`) :** création + activation, renommage, suppression et nettoyage des onglets orphelins (`browser_sessions::delete`), alignement de l'identité runtime (`offscreen_renderer`).
- **Dérivation SSOT (`editing_studio::passage_sync`) :** projection déterministe `effective_passages` et `derive_visual_passages` depuis la timeline `Script` avec horodatages et plages de caractères `start_char`/`end_char` exactes.
- **Waveforms & Parité Agent-First (`ui_bridge/parity_contract_tests.rs`, `agent_registry`) :** couverture `studio.audio.peaks`, `studio.visuals.sync_from_script`, `browser.session.delete`, respect strict des plafonds PERF-3 et `no_unprotected_commands`.
- **Synthèse réelle Studio (`ui_bridge/home.rs`) & Zéro flash (`AsyncView.svelte`) :** `build_studio_snapshot` exposé via `home.summary` dans `workspace_data.rs`, lecture synchrone du cache `moduleCache`/`keyCache` via `$derived` sans flash `Chargement…` ni warning Svelte.
- **Finitions Studio (`studio_text_audio.rs`, `Audio*`, `Preview*`, `TextCreativeSystemSection.svelte`) :** `proposalsNotice` purgé (`Value::Null`), mapping des labels moteurs vers `« Moteur natif Studio »`, contrôle segmenté `Edge TTS | Gemini TTS`, durées `MM:SS`, `preload="metadata"`, et **Inspecteur de Passage** réactif au curseur.

---

## 6. Revalidation Post-Audit UX6

- **Horodatage :** 2026-12-21 12:04 (heure locale), après les 6 correctifs post-audit et la passe `Invoke-MaintenanceGate.ps1` ci-dessous.
- **Périmètre :** les 6 correctifs post-audit (NavigatorRail, passages dérivés Texte/Visuels, repli de la préparation Visuels, mapping RPC, `durationUs` des crêtes audio, contrôles rapides) ont été appliqués **avant** cette passe.

### 6.1 Correctifs appliqués

| # | Périmètre | Changement |
| :-- | :--- | :--- |
| 1 | `resources/ui-v2/src/components/browser/NavigatorRail.svelte` | Bouton « Supprimer » de session : glyphe emoji `🗑` remplacé par `<Icon name="trash" size={13} />` (import `../Icon.svelte`, tracé `trash` déjà présent dans le catalogue). Aucun mojibake UTF-8 (`Ã`, `Â`, `â€`, U+FFFD) détecté sous `resources/ui-v2/src/` : `0`. |
| 2 | `src/editing_studio/passage_sync.rs` | Helpers `is_derived_passage_id`, `text_edits_target_derived_passage`, `visual_edits_target_derived_passage`, `materialize_derived_text_passages`, `materialize_derived_visual_passages`. Test unitaire `split_and_delete_on_derived_passage_materialize_it_first`. |
| 2 | `src/ui_bridge/studio_text_audio.rs` | `handle_text_audio_apply`, `handle_text_audio_split_passage`, `handle_text_audio_delete_passage` : matérialisation dans la mutation avant l'opération si un `derived:` est visé. |
| 2 | `src/editing_studio/script_visuals_edit.rs` | `apply_script_visual_edits_for_composition` (appelée par `handle_visuals_apply`) : matérialisation de `derive_visual_passages` dans le clone du document, avant le lot, dans la même sauvegarde atomique. |
| 2 | `src/editing_studio/text_audio.rs` | **Correction de bug trouvée par le test** : `split_passage_in_composition` répartissait les jetons sur le seul `start_us`, un mot à cheval sur le curseur gardait un `end_us` au-delà de la fin du premier passage, et la validation suivante le rejetait. Les fins de jetons du premier passage sont désormais bornées au curseur. |
| 3 | `resources/ui-v2/src/lib/visualsStore.svelte.ts` | `hydrateResponse` replie `preparationExpanded` **une seule fois par composition** (clé `projectId::compositionId`, Set `preparationInitializedKeys`) lorsque `placements.length === 0 && (passages.length === 0 \|\| passagesDerived)`. Les hydratations suivantes ne ré-écrasent jamais un dépliage manuel. |
| 4 | `src/agent_registry/catalog_cli_studio_ext.rs` | Mapping RPC ajouté en fin de `cli_studio_ext_commands()` : `cli.editing_studio.audio.peaks` → `studio.audio.peaks` ; `cli.editing_studio.visuals.sync_from_script` → `studio.visuals.sync_from_script`. |
| 5 | `resources/ui-v2/src/components/studio/audio/audioWaveformFast.ts` | `fetchNativeAudioPeaks(path, buckets, durationUs = 0)` transmet `durationUs` au RPC seulement si > 0. |
| 5 | `…/audio/audioTimelineAdapter.ts`, `…/timeline/timelineMediaVisuals.ts`, `…/timeline/studioTimelineStripLogic.ts`, `…/visuals/VisualsTimeline.svelte` | `durationUs` threaded jusqu'à `fetchNativeAudioPeaks` (`decodeAudioWaveformPeaks`, `requestAudioWaveform`) ; les appelants passent `clip.durationUs` / `vc.durationUs`. |
| 6 | Contrôles rapides | `HomeScreen.svelte` appelle `workspaceHub.activateChannel(channelId: string)`, signature conforme à `workspaceHub.svelte.ts:116`. `VoiceTakeBinPanel.svelte` : `preload="metadata"` (l.395) + `formatDurationClock` (l.134, affiché l.401). Aucune mention « -5 gratuit / mois » et aucune durée brute > 60 s dans `components/studio/audio/`. |

**Écart à signaler :** `AudioTimeline.svelte` n'a **pas** été modifié (contrainte explicite de ne pas toucher sa taille). Son appel `decodeAudioWaveformPeaks(p)` ne transmet donc pas `durationUs` : pour un MP3/M4A non encore en cache, le calcul natif est court-circuité et le repli navigateur (`decodeAudioData`) prend le relais. Le correctif complet exige un passage de `clip.duration_us` dans cet appel.

**Tests de la passe de revalidation :** la première passe de la Gate a révélé un échec (`split_and_delete_on_derived_passage_materialize_it_first`) : fixture à `schema_version: 4` alors que la version courante est `13`, puis clip non scindé silencieusement. Corrigé : fixture en version 13, assertions de nombre de clips ajoutées, et correction du bug de scission ci-dessus. La passe finale ci-dessous est verte.

### 6.2 Tailles exactes (octets, horodatage 2026-12-21 12:04)

| Fichier | Taille | Plafond | Statut |
| :--- | ---: | ---: | :--- |
| `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` | 24 502 | < 24 576 | OK |
| `resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte` | 13 402 | < 14 336 | OK (non modifié) |
| `resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` | 12 943 | < 14 336 | OK |
| `resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte` | 11 958 | < 12 288 | OK |
| `resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` | 11 654 | < 12 288 | OK |
| `resources/ui-v2/src/components/browser/NavigatorRail.svelte` | 20 055 | < 46 080 | OK |
| `resources/ui-v2/src/lib/visualsStore.svelte.ts` | 15 314 | < 46 080 | OK |
| `resources/ui-v2/src/components/studio/audio/audioWaveformFast.ts` | 4 297 | < 46 080 | OK |
| `resources/ui-v2/src/components/studio/audio/audioTimelineAdapter.ts` | 11 217 | < 46 080 | OK |
| `resources/ui-v2/src/components/studio/timeline/timelineMediaVisuals.ts` | 7 961 | < 46 080 | OK |
| `resources/ui-v2/src/components/studio/timeline/studioTimelineStripLogic.ts` | 16 465 | < 46 080 | OK |
| `src/editing_studio/text_audio.rs` | 174 151 | < 204 800 | OK |
| `src/editing_studio/script_visuals_edit.rs` | 52 219 | < 204 800 | OK |
| `src/editing_studio/passage_sync.rs` | 17 216 | < 204 800 | OK |
| `src/ui_bridge/studio_text_audio.rs` | 20 667 | < 204 800 | OK |
| `src/agent_registry/catalog_cli_studio_ext.rs` | 50 930 | < 204 800 | OK |

### 6.3 Intégrité et garde-fous

- **Fichiers protégés (working tree vs index, `git diff --name-only`) :** `0` modification dans l'arbre de travail. Aucun des 7 périmètres n'a été touché pendant cette passe.
- **Changements indexés préexistants (non touchés ici) :** `Cargo.toml`, `Cargo.lock`, `browser-runtime/src/*`, `src/storage/mod.rs` et `scripts/bridge-watch.ps1` apparaissent comme modifiés dans l'index par rapport à `HEAD` ; ils étaient déjà indexés avant cette session et n'ont pas été modifiés.
- **`#[allow(dead_code)]` / `std::process::Command::new` ajoutés :** `0` (diff vs `HEAD`).
- **Couleurs en dur** dans `timeline-canvas-profiles.css` et `navigator-workspace.css` : `0`.
- **Mojibake** sous `resources/ui-v2/src/` : `0`.

### 6.4 Compteurs de tests (passe finale)

- **Cargo test (`--workspace --bins --tests`) :** `PASS`, 2 114 tests réussis, 0 échec, 5 ignorés (répartis sur 6 binaires : 265 / 121 / 1 033 / 344 / 344 / 7).
- Le test ajouté `split_and_delete_on_derived_passage_materialize_it_first` passe (les 4 tests de `passage_sync` sont verts).
- **Cargo check** (`--workspace --bins --tests`) : 0 erreur, 0 avertissement.
- **Clippy** (`-D warnings`, `--workspace --bins --tests`) : 0 avertissement.

### 6.5 Passe complète de `Invoke-MaintenanceGate.ps1` (sans `-SkipTests`)

| # | Porte | Statut | Détail |
| :-- | :--- | :--- | :--- |
| 1 | Workspace Hygiene | **PASS** | aucun artefact résiduel |
| 2 | Modularity Budget | **PASS** | Rust > 200 Ko : 0 ; UI v2 > 45 Ko : 0 |
| 3 | Cargo Check | **PASS** | 0 erreur |
| 4 | Cargo Clippy (`-D warnings`) | **PASS** | 0 avertissement |
| 5 | Cargo Test | **PASS** | 2 114 réussis, 0 échec |
| 6 | UI v2 (`pnpm check` & `pnpm build`) | **PASS** | 0 erreur svelte-check ; entrée 77 KB (limite 205 KB), plus gros chunk 156,2 KB, total 2 411,3 KB, 125 assets |

**Overall Status : PASS (FAIL: 0, WARN: 0).** Rapport de la Gate : `native/track-content-desktop/docs/maintenance-gate-report.md`.

**Note :** `pnpm check` signale encore **3 avertissements d'accessibilité Svelte** (non bloquants pour la Gate, qui ne compte que le statut des portes) dans des fichiers que cette passe n'a pas modifiés : `components/governance/GovernanceDecisionInbox.svelte:268`, `components/studio/frame-design/FrameDesignCanvasStage.svelte:310`, `components/production/CreatorsRadarManageDrawer.svelte:109`.

### 6.6 Build final et smoke tests CLI

- `cargo build --manifest-path Cargo.toml --bin track-content-desktop` (profil `dev`) : **`BUILD_EXIT=0`**, binaire `target/debug/track-content-desktop.exe` (80 784 384 octets, 2026-12-21 12:04).
- `target/debug/track-content-desktop.exe --compact browser cdp` : **`SMOKE1_EXIT=0`**
- `target/debug/track-content-desktop.exe --compact agent search "session" --limit 5` : **`SMOKE2_EXIT=0`**

### 6.7 Statut

Les 6 correctifs sont appliqués et couverts par la passe. Points ouverts : (a) `AudioTimeline.svelte` ne transmet pas encore `durationUs` (décision de ne pas le modifier) ; (b) les 3 avertissements Svelte d'accessibilité préexistants.
