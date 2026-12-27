# LOT-PK1-SPEC — Packaging & Boucle Rétention (Simulateur Feed YouTube + Squint Test, Audit Anti-Répétition & Hook 0–5 s)

Date : 2026-12-21
Statut : **CLÔTURÉ · VALIDÉ (6/6 Gate PASS, 2 119 tests)**
Base vérifiée : HEAD `806f7e49` (workspace Cargo multi-crates, 38 Skills Globaux, `dirtyCount: 0`)
Cible : `native/track-content-desktop/` (Rust edition 2024 · SQLite SSOT · Svelte 5 UI v2 · 0 EUR · Zéro IA Locale)
Rapport consolidé obligatoire : `native/track-content-desktop/docs/packaging-retention-evolution/LOT-PK1-REPORT.md`

---

## 1. Objectif
Fermer la dernière maille critique avant les publications pilotes multi-niches (**BenchLab EP01**, **Stuxnet**, **ASML**) :
1. **Audit Packaging & Anti-Répétition par Niche (`src/editing_studio/packaging_audit.rs`) :**
   - Vérifie de manière déterministe le titre, le texte miniature (`thumbnailHeadline`), le badge et la cohérence contre la `thumbnailFormula` de la niche (`maxWords`), les contraintes mobile YouTube (`<= 60–65` car.), la redondance paresseuse **Titre ↔ Miniature** (recopie mot pour mot au lieu de complémentarité) et l'**anti-répétition de chaîne** (chevauchement lexical Jaccard et préfixes répétés face aux derniers sujets de `channel_plan_items` dans la même niche).
   - Parité Agent-First complète : CLI `editing-studio packaging audit`, RPC `studio.packaging.audit` (en lecture seule dans `workspace_leases/guard.rs`), schéma `schemas/studio-packaging-audit-request.v1.schema.json` et entrée SSOT `cli.editing_studio.packaging.audit`.
2. **Simulateur de Feed YouTube Réel + Squint Test dans le Studio Miniature (`FrameReviewFeedSimulatorModal.svelte`) :**
   - Bouton 1-clic **`Aperçu Feed YouTube`** + bouton **`Audit Packaging`** dans `FrameReviewThumbnailComposer.svelte` (zéro modification de `StudioFrameReviewView.svelte`).
   - Insère la miniature en cours (`previewCanvas.toDataURL('image/png')`) et le titre de l'épisode au milieu des **vraies miniatures concurrentes de la niche** chargées via `creators.videos.list` (avec repli propre hors-ligne sur 5 cartes neutres réalistes).
   - 3 mises en page (**Feed Mobile 360 px**, **Grille Accueil Desktop**, **Colonne Suggestions**), bascule **Thème Clair / Sombre YouTube**, pastille de durée en bas à droite (`10:24`), troncature mobile réaliste (`~60 car.`), et **Squint Test 1-clic** (flou gaussien `4 px` + réduction de taille pour juger la lisibilité instantanée de la silhouette et du contraste).
3. **Boucle Rétention 0–5 s, Verrou `packaging_audit_ready` & `transitionOut` :**
   - Dans `src/editing_studio/retention_audit.rs` : ajouter la détection **`SLOW_OPENING_HOOK`** sur les **5 premières secondes** (`EARLY_HOOK_WINDOW_SEC = 5.0`) si aucun clip visuel actif ne démarre dans `[0, 1.5 s]` ou si le plan d'ouverture reste statique sur toute la fenêtre 0–5 s.
   - Dans `AUTO_CHECK_KINDS` (`23 → 24`) : ajouter `"packaging_audit_ready"` avec parité stricte sur les **6 schémas JSON** vérifiés par `qrm1_schema_enum_parity_across_all_six_request_schemas`, validation dans `verifier.rs` et évaluation dans `verifier/quality.rs`.
   - Dans `schemas/visual-shot-list.v1.schema.json` : ajouter la propriété optionnelle `"transitionOut"` (`string`, max 64 car., ex. `"match_cut"`, `"j_cut"`, `"whip_pan"`, `"hard_cut"`) sur chaque scène (100 % rétrocompatible).
   - Mettre à jour `resources/editing-studio/workflow-skills/thumbnail_studio_subject_cutout.md` pour intégrer le Simulateur de Feed, le Squint Test et `editing-studio packaging audit` (le total global reste à **38 Skills Globaux**, zéro casse de compteur).

---

## 2. Garde-fous Invariants (Strictement Protégés)
- **ZÉRO modification** de : `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `resources/ui-v2/pnpm-lock.yaml`, `src/storage/mod.rs`, `browser-runtime/**`, `scripts/bridge-watch.ps1`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte`.
- **Budgets stricts :** `0` fichier Rust `> 200 Ko`, `0` fichier UI v2 `src/` `> 45 Ko`, plafonds PERF-3 intacts, `0` `#[allow(dead_code)]`, `0` `#[allow(clippy::...)]`, `0` `std::process::Command::new` brut, `100 %` `tokens.css` (aucune couleur hex codée en dur hors aperçu simulé YouTube explicitement isolé en variables CSS locales ou tokens), `0` `<form>` natif.
- **Mode 100 % Code-Only** jusqu'à la fin de toutes les écritures : **0** `cargo`, **0** `pnpm`, **0** `Invoke-MaintenanceGate.ps1` avant la Section 5.

---

## 3. Inventaire Exact des Fichiers (Vérifié sur HEAD `806f7e49`)

### Nouveaux fichiers à créer (3)
1. `native/track-content-desktop/src/editing_studio/packaging_audit.rs` *(<= 16 Ko)*
2. `native/track-content-desktop/schemas/studio-packaging-audit-request.v1.schema.json`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/FrameReviewFeedSimulatorModal.svelte` *(<= 14 Ko)*

### Fichiers existants à modifier (chirurgical)
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(exposer `pub mod packaging_audit;`)*
2. `native/track-content-desktop/src/editing_studio/retention_audit.rs` *(ajouter `EARLY_HOOK_WINDOW_SEC = 5.0` + contrôle `SLOW_OPENING_HOOK` + test unitaire dédié)*
3. `native/track-content-desktop/src/agent_cli/editing_studio/supervision.rs` *(ajouter `pub fn run_packaging(subcommand: &str, args: &[String]) -> Result<(), String>`)*
4. `native/track-content-desktop/src/agent_cli/editing_studio.rs` *(ajouter `"editing-studio packaging audit ..."` dans `COMMANDS` et router `["packaging", sub, rest @ ..]` vers `supervision::run_packaging` ; vérifier aussi `src/agent_cli/mod.rs` si le dispatch `editing-studio` liste les sous-commandes explicitement)*
5. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `"studio-packaging-audit-request.v1.schema.json"`)*
6. `native/track-content-desktop/src/ui_bridge/studio_x7_ops.rs` *(ajouter `"studio.packaging.audit"`)*
7. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(ajouter `|| m.starts_with("studio.packaging.")` sur la branche `studio_x7_ops::dispatch`)*
8. `native/track-content-desktop/src/workspace_leases/guard.rs` *(ajouter `"studio.packaging.audit"` dans `READ_METHODS`)*
9. `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` *(déclarer `cli.editing_studio.packaging.audit` ↔ `"studio.packaging.audit"` avec schéma `studio-packaging-audit-request.v1.schema.json`)*
10. `native/track-content-desktop/src/niche_forge/mod.rs` *(passer `AUTO_CHECK_KINDS` de `23` à `24` en ajoutant `"packaging_audit_ready"`)*
11. Les **6 schémas de parité `AUTO_CHECK_KINDS`** (obligatoire pour `qrm1_schema_enum_parity_across_all_six_request_schemas`) :
    - `native/track-content-desktop/schemas/niche-forge-skill-request.v1.schema.json`
    - `native/track-content-desktop/schemas/niche-forge-template-request.v1.schema.json`
    - `native/track-content-desktop/schemas/active-planner-project-skill-request.v1.schema.json`
    - `native/track-content-desktop/schemas/active-planner-update-step-request.v1.schema.json`
    - `native/track-content-desktop/schemas/active-planner-insert-step-request.v1.schema.json`
    - `native/track-content-desktop/schemas/channel-plan-item-request.v1.schema.json`
12. `native/track-content-desktop/src/active_planner/verifier.rs` *(valider `"packaging_audit_ready"` dans `validate_checks` : `0.0..=100.0` avec `"eq" | "lte" | "gte"`, ou `Value::Bool(true)` / `"exists"`)*
13. `native/track-content-desktop/src/active_planner/verifier/quality.rs` *(évaluer `"packaging_audit_ready"` + 1 test unitaire PASS/FAIL)*
14. `native/track-content-desktop/schemas/visual-shot-list.v1.schema.json` *(ajouter propriété optionnelle `"transitionOut": { "type": "string", "maxLength": 64 }` sur `scenes.items.properties`)*
15. `native/track-content-desktop/resources/editing-studio/workflow-skills/thumbnail_studio_subject_cutout.md` *(documenter Simulateur de Feed, Squint Test et `editing-studio packaging audit`)*
16. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte` *(ajouter boutons `Aperçu Feed` et `Audit Packaging`, badge résultat inline compact, et montage de `<FrameReviewFeedSimulatorModal />` — taille finale `< 24 Ko`)*
17. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `"src/editing_studio/packaging_audit.rs"`, `"schemas/studio-packaging-audit-request.v1.schema.json"`, `"resources/ui-v2/src/components/studio/frame-review/FrameReviewFeedSimulatorModal.svelte"` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## 4. Spécifications Techniques Détaillées

### A. Moteur `src/editing_studio/packaging_audit.rs`
Types exposés (`#[serde(rename_all = "camelCase")]`) :
- `PackagingAuditInput` :
  - `title: String` *(titre de la vidéo)*
  - `thumbnail_headline: String` *(texte incrusté sur la miniature)*
  - `badge: String` *(optionnel)*
  - `max_thumbnail_words: usize` *(défaut `4`, résolu depuis `niche_style_profiles.thumbnail_formula_json.maxWords` si disponible en SQLite)*
  - `recent_titles: Vec<String>` *(titres récents de la même chaîne issus de `channel_plan_items`)*
  - `recent_thumbnail_concepts: Vec<String>` *(concepts/textes miniatures récents de la même chaîne)*
- `PackagingFinding` : `{ code: String, severity: String ("blocker" | "warning" | "info"), message: String, suggestion: String }`
- `PackagingAuditReport` :
  - `ok: bool` (`blocker_count == 0 && packaging_score >= 70`)
  - `packaging_score: u8` (`0..=100`)
  - `verdict: String`
  - `title_char_count: usize`
  - `thumbnail_word_count: usize`
  - `max_thumbnail_words: usize`
  - `title_thumbnail_overlap_pct: u8` *(0..=100)*
  - `max_recent_title_similarity_pct: u8` *(0..=100)*
  - `blocker_count: usize`
  - `warning_count: usize`
  - `findings: Vec<PackagingFinding>`

**Règles de scoring déterministe (point de départ `100`, borné `[0, 100]`) :**
1. **Titre vide** → `blocker` (`TITLE_EMPTY`), `-45`.
2. **Longueur titre mobile :**
   - `> 100` car. → `blocker` (`TITLE_EXCEEDS_YOUTUBE_LIMIT`), `-35`.
   - `> 65` car. → `warning` (`TITLE_TRUNCATED_ON_MOBILE`), `-12` (suggérer de placer la promesse clé avant 60 caractères).
3. **Plafond mots miniature (`max_thumbnail_words`) :**
   - `thumbnail_word_count > max_thumbnail_words + 2` → `blocker` (`THUMBNAIL_TOO_MANY_WORDS`), `-25`.
   - `thumbnail_word_count > max_thumbnail_words` → `warning` (`THUMBNAIL_ABOVE_NICHE_MAX_WORDS`), `-12`.
4. **Redondance Titre ↔ Miniature (`TITLE_THUMBNAIL_DUPLICATE`) :**
   - Tokenisation normalisée (minuscules, alphanumérique, filtre mots-outils courts `<= 2` car.).
   - Si `thumbnail_word_count >= 2` et taux d'inclusion des mots significatifs de la miniature dans le titre `>= 75 %` → `warning` (`TITLE_THUMBNAIL_DUPLICATE`), `-15` (*« La miniature répète le titre au lieu de le compléter ; créez une tension complémentaire. »*).
5. **Anti-Répétition de Chaîne (`CHANNEL_TITLE_REPETITION`) :**
   - Similarité de Jaccard sur tokens significatifs entre `title` et chaque entrée de `recent_titles` (hors égalité exacte avec le sujet courant si `exclude_item_id` ou titre strictement identique au projet courant filtré).
   - Si `max_sim >= 65 %` → `warning` (`CHANNEL_TITLE_REPETITION`), `-18` (risque de contenu perçu comme répétitif).
   - Si les 3 premiers mots normalisés du titre sont identiques à un titre récent → `warning` (`REPEATED_TITLE_OPENING_PATTERN`), `-10`.
6. **Helper DB `audit_packaging_from_db(conn, project_id, channel_id, title, thumbnail_headline, badge)` :**
   - Lit `maxWords` dans `niche_style_profiles.thumbnail_formula_json` (si présent).
   - Lit jusqu'à 12 `title` et `thumbnail_concept` récents dans `channel_plan_items` pour le même `(account_id, channel_id)` (en excluant l'item lié au `project_id` courant s'il existe).
   - Appelle la fonction pure `audit_packaging(&input)` (100 % testable hors-ligne sans DB).

### B. CLI, RPC & Contrat `studio-packaging-audit-request.v1.schema.json`
- **CLI :** `editing-studio packaging audit [--project <id>] [--channel-id <id>] --title "<titre>" [--thumbnail-headline "<texte>"] [--badge "<badge>"] [--max-words <n>]`
  - Si `--title` est absent, tente de le résoudre depuis `channel_plan_items` (lié au projet actif) ou `projects.title`.
- **RPC (`studio.packaging.audit` dans `studio_x7_ops.rs`) :** accepte `{ projectId?, channelId?, title, thumbnailHeadline?, badge?, maxWords? }` et renvoie le JSON `PackagingAuditReport`. Déclaré en lecture seule dans `workspace_leases/guard.rs::READ_METHODS`.
- **Verrou `packaging_audit_ready` (`verifier/quality.rs`) :**
  - Lit `title` et `thumbnailHeadline` depuis `request.metrics` / `request.flags` (ou fallback sur `channel_plan_items` lié au `plan.project_id`), exécute `audit_packaging_from_db`, et valide `report.blocker_count == 0 && f64::from(report.packaging_score) >= threshold` (seuil par défaut `75.0`).

### C. Hook 0–5 s dans `src/editing_studio/retention_audit.rs`
- Ajouter `pub const EARLY_HOOK_WINDOW_SEC: f64 = 5.0;`.
- Dans `audit_composition_retention_with_config`, vérifier si la composition dure `> 5.0 s` :
  - Y a-t-il au moins un clip visuel actif (`video_clips`, `image_clips`, `text_clips`, `graphic_clips`) commençant dans `[0, 1_500_000]` µs ?
  - Si non → ajouter un hotspot `SLOW_OPENING_HOOK` (`severity: "warning"`, `start_us: 0`, `duration_us: 5_000_000`, message clair sur l'absence de visuel dans les 1,5 premières secondes) et appliquer `-10` sur `hook_score` (saturating).
  - Si un seul clip image/vidéo statique (sans keyframe, sans `stage_action`, sans effet, sans texte overlay) couvre toute la fenêtre `[0, 5_000_000]` µs sans changement → ajouter `SLOW_OPENING_HOOK` (`severity: "warning"`) et `-10` sur `hook_score`.
  - Conserver 100 % des tests unitaires existants de `retention_audit.rs` verts.

### D. Simulateur de Feed YouTube + Squint Test (`FrameReviewFeedSimulatorModal.svelte`)
- Composant autonome `< 14 Ko` monté depuis `FrameReviewThumbnailComposer.svelte`.
- Props : `{ open: boolean, thumbnailDataUrl: string | null, videoTitle: string, channelName: string, durationLabel: string, onClose: () => void }`.
- Au montage (`$effect` quand `open === true`), charge en silence jusqu'à 5 vidéos de la niche via `rpc('creators.videos.list', { tab: 'followed', limit: 6 })` (si vide ou erreur, bascule sur 5 cartes neutres réalistes locales).
- Contrôles en barre haute :
  - **Vue :** `Mobile (360 px)` · `Accueil Desktop` · `Suggestions`
  - **Thème YouTube simulé :** `Clair` · `Sombre`
  - **Test visuel :** bascule **`Squint Test (flou 4 px)`** (`filter: blur(4px)` sur les vignettes pour tester l'accroche silhouette/contraste en 1 seconde)
  - Champ d'édition rapide du titre simulé (synchronisé pour tester la troncature ~60 car. en direct).
- Ferme proprement sur `Escape` et clic sur le bouton Fermer.
- Dans `FrameReviewThumbnailComposer.svelte` :
  - Bouton **`Aperçu Feed`** (capture `previewCanvas.toDataURL('image/png')` et ouvre la modale).
  - Bouton **`Audit Packaging`** (appelle `rpc('studio.packaging.audit', { projectId, title, thumbnailHeadline: config.headline, badge: config.badge })` et affiche un bandeau compact `Score /100 · Verdict` + findings).

### E. Tests Unitaires Obligatoires (Hors-Ligne)
1. `src/editing_studio/packaging_audit.rs` (`mod tests`, 3 tests) :
   - `packaging_audit_passes_clean_complementary_title_and_thumbnail`
   - `packaging_audit_flags_word_overflow_mobile_truncation_and_title_thumbnail_duplicate`
   - `packaging_audit_detects_channel_title_repetition_and_repeated_opening`
2. `src/editing_studio/retention_audit.rs` : `retention_audit_flags_slow_opening_hook_in_first_5_seconds`
3. `src/active_planner/verifier/quality.rs` : `quality_checks_enforce_packaging_audit_ready_pass_and_fail`

---

## 5. Passe Unique de Validation Finale (Strictement Après Tout le Code)
1. **Pré-contrôle groupé :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` *(0 erreur)*
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests` *(0 erreur)*
2. **Porte de Maintenance Unifiée UNIQUE (6/6 PASS obligatoire) :**
   - `powershell -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`
   - Exiger **`Overall Status: PASS (FAIL: 0, WARN: 0)`** (`Rust >200KB: 0`, `UI v2 >45KB: 0`, `Clippy 0 warning`, `Cargo Test 0 failed`, `UI v2 dist built` avec chunk entrée `<= 205 KB`).
3. **Build Debug Final + 3 Smoke Tests CLI :**
   - `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
   - `track-content-desktop --compact editing-studio packaging audit --title "n8n vs Make vs Zapier : le test sur 10 000 taches" --thumbnail-headline "10x MOINS CHER"` *(vérifier `ok: true`, score élevé)*
   - `track-content-desktop --compact agent search "packaging audit" --limit 5` *(vérifier `cli.editing_studio.packaging.audit` présent)*
   - `track-content-desktop --compact agent schema studio-packaging-audit-request.v1` *(vérifier EXIT 0)*
4. **Rédaction du Rapport Consolidé :**
   - Écrire `native/track-content-desktop/docs/packaging-retention-evolution/LOT-PK1-REPORT.md` avec : tableau exact 6/6 de `Invoke-MaintenanceGate.ps1`, tailles exactes en octets de tous les fichiers créés/modifiés, preuve d'intégrité des fichiers protégés (`git diff --name-only`), et sorties exactes des 3 smoke tests CLI.
