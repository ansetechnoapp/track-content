# LOT-QRM234-COMBINED-SPEC — Exécution Groupée QRM2 + QRM3 + QRM4 (Code-Only par Vagues → 1 Seule Passe Cargo/Gate)

Date : 2026-12-17  
Plan directeur : `native/track-content-desktop/docs/quality-retention-monetization/MASTER-PLAN.md`  
Périmètre : **Bloc A (QRM2) + Bloc B (QRM3) + Bloc C (QRM4) + Passe Unique de Validation (Bloc D)**  
Rapport obligatoire en fin de Passe Unique : `native/track-content-desktop/docs/quality-retention-monetization/LOT-QRM234-REPORT.md`

---

## 0. Règles Absolues & Discipline « Code-Only → 1 Seule Passe »

1. **Discipline de build stricte :**
   - Lors des **Blocs A, B et C**, l'agent écrit **uniquement le code, les schémas, les skills et les tests** — **INTERDICTION** de lancer `cargo check`, `cargo clippy`, `cargo test`, `cargo build`, `pnpm check`, `pnpm build` ou `Invoke-MaintenanceGate.ps1`.
   - Lors du **Bloc D (Passe Unique)** :
     1) Diagnostic rapide `pnpm check` + `cargo check --bins --tests` → corriger toutes les erreurs de compilation/typage d'un coup.
     2) **1 seule exécution** de `Invoke-MaintenanceGate.ps1` (complet **6/6** sans `-SkipTests`, Desktop fermé) qui prouve Hygiène, Modularité, Check, Clippy `-D warnings`, tous les tests Rust et `pnpm check/build`.
     3) **1 seule exécution** de `cargo build --bin track-content-desktop` + 4 smoke tests CLI + rédaction de `LOT-QRM234-REPORT.md`.
2. **11 fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :**
   - `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage.rs`
   - `native/track-content-desktop/src/editing_studio/text_audio.rs`
   - `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
   - `scripts/bridge-watch.ps1`
3. **Hygiène & modularité strictes :**
   - `0 #[allow(dead_code)]`, `0 std::process::Command::new`.
   - Aucun fichier Rust `> 200 Ko`, aucun fichier UI v2 `> 45 Ko`.
   - `100 % tokens.css` (0 couleur hex/# ou rgba codée en dur en UI v2), `0 <form>` sous `components/planner/`.
   - **Zéro dépendance circulaire :** `editing_studio` n'importe jamais `active_planner` ni `niche_forge` ; `active_planner` peut ouvrir `CapabilityLabStore` via la base SQLite.
   - **Budget petit agent :** `active-planner next` strictement `<= 6 000` octets.

---

# BLOC A (LOT QRM2) — Cadence de Revue Configurable & Lot de Retours Fin de Vidéo

*(Ne lancer aucune commande `cargo` ni `pnpm` dans ce bloc.)*

## A.1 Contrat `ReviewPolicy` & Cascade 3 Niveaux (Paramètres → Chaîne → Projet)

1. **Modèle partagé `ReviewPolicy` dans `native/track-content-desktop/src/niche_forge/store_skills.rs` (ré-exporté par `src/niche_forge/mod.rs`) :**
   ```rust
   pub const REVIEW_MODES: [&str; 3] = ["every_5min", "custom_interval", "full_auto_end_review"];
   pub const DEFAULT_REVIEW_INTERVAL_SEC: u32 = 300;
   pub const GLOBAL_REVIEW_POLICY_SETTING_KEY: &str = "active_planner_review_policy_default_v1";

   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(default, rename_all = "camelCase", deny_unknown_fields)]
   pub struct ReviewPolicy {
       pub mode: String,
       pub interval_sec: u32,
       pub full_auto_keep_initial_angle_gate: bool,
       pub silent_self_audit_hook_30s: bool,
       pub keep_final_export_gate: bool,
   }
   ```
   - `Default`: `mode: "every_5min"`, `interval_sec: 300`, `full_auto_keep_initial_angle_gate: true` *(Option 1 par défaut)*, `silent_self_audit_hook_30s: true`, `keep_final_export_gate: true`.
   - `pub fn normalize(mut self) -> ForgeResult<Self>` :
     - Valide `REVIEW_MODES.contains(&self.mode.as_str())`.
     - Si `mode == "every_5min"`, force `interval_sec = 300`.
     - Si `mode == "custom_interval"`, valide `60 <= interval_sec <= 1800`.
     - Si `mode == "full_auto_end_review"`, borne `interval_sec` à `300` (non bloquant intermédiaire).
     - `silent_self_audit_hook_30s` reste toujours `true` (auto-audit silencieux agent garanti non désactivable).
2. **Migration douce SQLite sur 2 tables (0 touche à `src/storage.rs`) :**
   - **`src/niche_forge/store.rs` (`initialize` + `ensure_style_profile_columns`) :**
     - Vérifier via `PRAGMA table_info(niche_style_profiles)` ; si absente, exécuter `ALTER TABLE niche_style_profiles ADD COLUMN review_policy_json TEXT NOT NULL DEFAULT '{}';`.
     - Ajouter `#[serde(default)] pub review_policy: ReviewPolicy` sur `NicheStyleProfile` (`src/niche_forge/mod.rs`), `STYLE_COLUMNS`, `style_from_row` (si `"{}"` ou vide → `ReviewPolicy::default()`), `StyleRequest` (`#[serde(default)] review_policy: Option<ReviewPolicy>`) et `save_style`.
     - Mettre à jour `schemas/niche-forge-style-request.v1.schema.json` avec la propriété optionnelle `"reviewPolicy"`.
   - **`src/active_planner/store.rs` (`initialize` + `ensure_plan_columns`) :**
     - Vérifier via `PRAGMA table_info(active_plans)` ; si absente, exécuter `ALTER TABLE active_plans ADD COLUMN review_policy_json TEXT NOT NULL DEFAULT '{}';`.
     - Ajouter `#[serde(default)] pub review_policy: ReviewPolicy` sur `ActivePlanRecord` (`src/active_planner/mod.rs`), `PLAN_COLUMNS`, `plan_from_row` et `insert_plan` (`plan_init.rs`).
3. **Résolution en cascade & application réelle aux portes humaines ◆ :**
   - Créer un nouveau module dédié **`native/track-content-desktop/src/active_planner/review_policy.rs`** (**`< 12 000` o**) qui expose :
     - `load_global_default_review_policy(&Database) -> ReviewPolicy` (lit `db.setting_value(GLOBAL_REVIEW_POLICY_SETTING_KEY)`, repli `ReviewPolicy::default()`).
     - `save_global_default_review_policy(&Database, &ReviewPolicy) -> PlannerResult<ReviewPolicy>` (valide via `normalize()`, persiste via `db.set_setting_value(...)`).
     - `resolve_effective_policy(store, channel_id, explicit_override: Option<ReviewPolicy>) -> ReviewPolicy` :
       1. `explicit_override` si fourni,
       2. sinon `niche_style_profiles.review_policy_json` si non vide / non `"{}"`,
       3. sinon `load_global_default_review_policy(&store.database)`.
     - `pub fn apply_review_policy_to_steps(steps: &mut [ActivePlanStepRecord], policy: &ReviewPolicy)` :
       - **Invariant absolu :** ne retire JAMAIS un `auto_check` métier anti-slop (QG1 / QRM1) — seul le check `"human_decision_resolved"` suit `requires_human_gate`.
       - En `mode == "full_auto_end_review"` :
         - `idea_angle_selection` : `requires_human_gate = policy.full_auto_keep_initial_angle_gate` (Option 1 = `true` par défaut, Option 2 = `false`), ajoute/retire `human_decision_resolved` en conséquence.
         - `thumbnail_variants_creation` : `requires_human_gate = false` (retire `human_decision_resolved`) pour éviter toute interruption avant la revue finale.
         - `human_segment_review` : `requires_human_gate = true` (`decision_kind = Some("review_segment")`), objectif mis à jour pour indiquer la revue globale de fin de vidéo.
         - `final_export_and_archive` : `requires_human_gate = policy.keep_final_export_gate`.
       - En `mode == "every_5min"` ou `"custom_interval"` :
         - Conserve les portes humaines standard (`idea_angle_selection`, `human_segment_review`, `thumbnail_variants_creation`, `final_export_and_archive` selon `keep_final_export_gate`) et inscrit la cadence (`interval_sec`) dans l'objectif de `human_segment_review`.
     - Méthodes sur `ActivePlannerStore` :
       - `get_review_policy(scope: &str, project_id: Option<&str>, channel_id: Option<&str>) -> PlannerResult<Value>` (`scope` parmi `"global" | "channel" | "project"`).
       - `set_review_policy(scope: &str, project_id: Option<&str>, channel_id: Option<&str>, payload: &Value) -> PlannerResult<Value>` (en `"project"`, met à jour `active_plans.review_policy_json` et ré-applique `apply_review_policy_to_steps` uniquement aux étapes encore `pending` ou `active`).
   - Dans `src/active_planner/plan_init.rs` : ajouter `review_policy: Option<ReviewPolicy>` sur `InitRequest`, résoudre via `resolve_effective_policy`, appliquer `apply_review_policy_to_steps`, et mettre à jour `schemas/active-planner-init-request.v1.schema.json`.
   - Dans `src/active_planner/mission.rs` + `mod.rs` : ajouter un champ compact `#[serde(default)] pub review_policy: ReviewPolicy` dans `MissionPacket` (~90 o) et vérifier que `active-planner next` reste `<= 6 000` octets.

## A.2 Pont « Remarques *Lecteur vidéo* → Plan, Skills & Capability Lab » (`review_batch.rs`)

Créer **`native/track-content-desktop/src/active_planner/review_batch.rs`** (**`< 16 000` o**) et le déclarer dans `src/active_planner/mod.rs` :

1. **Contrat de requête (`schemas/active-planner-review-batch-request.v1.schema.json`) :**
   ```json
   {
     "versionId": "optional string",
     "agentId": "optional string",
     "items": [
       {
         "commentId": "required string",
         "route": "timeline_fix | project_skill | niche_skill | software_gap",
         "targetStepKey": "optional string",
         "phase": "optional string",
         "note": "optional string"
       }
     ]
   }
   ```
   - Si `items` est vide et `versionId` est fourni, collecter automatiquement tous les commentaires `selected_for_batch == true` (ou `status == "needs_correction"`) de cette version via `self.studio.comments(project_id, version_id, 0, 250)` avec `route = "timeline_fix"` par défaut.
   - Sinon, résoudre chaque `commentId` via `self.studio.comments_for_comment(project_id, &item.comment_id)`.
2. **Routage déterministe par item (`apply_review_batch(project_id, payload) -> PlannerResult<ReviewBatchReport>`) :**
   - **`"timeline_fix"` :**
     - Déterminer `step_key` cible (`targetStepKey` si fourni, sinon `"timeline_rough_cut"` si présente dans le plan, sinon étape courante ou dernière étape `"assembly"`).
     - Si l'étape est déjà `"done"` ou `"skipped"`, la rouvrir via `self.reopen_step(project_id, &step_key, ...)` avec le timecode exact (`format!("{:02}:{:02}", sec / 60, sec % 60)`), `proof_path` et le texte du commentaire.
     - Si plusieurs remarques ciblent des timecodes distincts ou si `targetStepKey` n'existe pas, insérer une micro-étape chirurgicale `review_fix_<short_id>` via `self.insert_step(...)` avec `phase = item.phase.unwrap_or("assembly")` et `requires_human_gate = false`.
   - **`"project_skill"` :**
     - Appeler `self.upsert_project_skill(project_id, ...)` avec un slug déterministe `rev-<short_hash>`, `scopeKind: "phase"` (ou `"project"`), `origin: "human_feedback"`, `rulesAdd: [format!("[{:02}:{:02}] {}", ...)]`.
   - **`"niche_skill"` :**
     - Créer le `project_skill` comme ci-dessus puis appeler `self.promote_project_skill(project_id, &skill_id, ...)` pour promouvoir la leçon vers `niche_skills` (+ auto-sync `ChannelDna`).
   - **`"software_gap"` :**
     - Ouvrir `CapabilityLabStore` sur le même chemin SQLite que `self.database.connection` (même pattern que `verifier.rs` pour `CreatorsRadarStore`, repli `CapabilityLabStore::open()`) et enregistrer un gap structuré (titre dérivé du commentaire, description incluant `project_id`, timecode et `proof_path`, `category` déduite ou `"editing_studio"`, `severity: "medium"`).
3. **Retour `ReviewBatchReport` :**
   `{ ok, projectId, processedCount, reopenedSteps, insertedSteps, createdProjectSkills, promotedNicheSkills, loggedSoftwareGaps, items: [...] }`.

## A.3 Parité CLI + RPC + Schémas v1 + SSOT (QRM2)

- **2 nouveaux schémas v1 :**
  - `native/track-content-desktop/schemas/active-planner-review-policy-request.v1.schema.json`
  - `native/track-content-desktop/schemas/active-planner-review-batch-request.v1.schema.json`
  *(Enregistrer dans `src/agent_cli/schemas.rs`.)*
- **CLI (`src/agent_cli/active_planner.rs`) :**
  - `active-planner review-policy get [--scope global|channel|project] [--project-id <id>] [--channel-id <id>]`
  - `active-planner review-policy set <request.json> [--scope global|channel|project] [--project-id <id>] [--channel-id <id>]`
  - `active-planner apply-review-batch <project-id> <request.json>`
- **RPC (`src/ui_bridge/active_planner.rs`) :**
  - `active_planner.review_policy.get`
  - `active_planner.review_policy.set` *(émet `active_planner.updated` si scope channel/project)*
  - `active_planner.apply_review_batch` *(émet `active_planner.updated` + `capability_lab.updated` si gap créé)*
- **SSOT (`src/agent_registry/catalog_cli_active_planner.rs` + `parity_contract_tests.rs`) :**
  - Indexer `cli.active_planner.review_policy.get`, `cli.active_planner.review_policy.set` et `cli.active_planner.apply_review_batch`.

## A.4 UI v2 QRM2 (100 % `tokens.css`, 0 `<form>`, tous `< 45 Ko`)

1. **Nouveau composant `resources/ui-v2/src/components/planner/PlannerReviewPolicyBar.svelte` (`< 8 Ko`, 0 `<form>`) :**
   - Props : `scope: 'global' | 'channel' | 'project'`, `projectId?: string`, `channelId?: string`, `compact?: boolean`.
   - Charge/sauvegarde via `rpc('active_planner.review_policy.get' / 'set', ...)`.
   - Sélecteur segmenté 3 modes : **`5 min (défaut)`** · **`Personnalisé`** *(entrée minutes 1–30)* · **`Tout auto (revue fin)`**.
   - Quand **`Tout auto (revue fin)`** est sélectionné (et visible dans Paramètres généraux) : afficher la bascule explicite **`Valider l'angle au démarrage (Option 1 · défaut)`** (`fullAutoKeepInitialAngleGate`: `true` = choix d'angle puis zéro pause / `false` = 100 % autonome dès le départ).
   - Pastille discrète : *« Auto-audit silencieux Hook 0–30 s actif »*.
2. **Montage sur les 3 écrans :**
   - `resources/ui-v2/src/components/screens/settings/SettingsOverviewTab.svelte` : carte *« Cadence de revue agent »* avec `<PlannerReviewPolicyBar scope="global" />`.
   - `resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` : îlot/bandeau `<PlannerReviewPolicyBar scope="channel" channelId={...} compact />`.
   - `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` : barre compacte `<PlannerReviewPolicyBar scope="project" projectId={...} compact />`.
3. **Pont 1-clic dans `resources/ui-v2/src/components/studio/video-review/VideoReviewCommentsPanel.svelte` (rester `< 26 Ko`) :**
   - État local `routeByCommentId = $state<Record<string, 'timeline_fix' | 'project_skill' | 'niche_skill' | 'software_gap'>>({})`.
   - Sur chaque carte commentaire sélectionnable (`status === 'needs_correction'`) : petite ligne de 4 puces compactes (`Retouche` · `+ Skill Projet` · `+ Skill Chaîne` · `Gap Logiciel`).
   - Dans le pied de lot (quand `selectedCount > 0`) : bouton **`Envoyer au Plan & Skills ({selectedCount})`** qui appelle `rpc('active_planner.apply_review_batch', { projectId, versionId, items })` et affiche un bandeau résumé (étapes rouvertes/insérées, skills créés/promus, gaps enregistrés).

---

# BLOC B (LOT QRM3) — Option Affiliation & Sponsoring Zéro-Bruit (`channel_plan` + `creators_radar`)

*(Ne lancer aucune commande `cargo` ni `pnpm` dans ce bloc.)*

## B.1 Modèle Optionnel `MonetizationPlan` & Migration Douce (`channel_plan`)

1. **Types dans `native/track-content-desktop/src/channel_plan/mod.rs` :**
   ```rust
   pub const MONETIZATION_MODES: [&str; 3] = [
       "adsense_only",
       "adsense_plus_affiliate",
       "adsense_plus_sponsor",
   ];

   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(default, rename_all = "camelCase", deny_unknown_fields)]
   pub struct MonetizationPlan {
       pub mode: String,
       pub offer_name: String,
       pub affiliate_url_or_note: String,
       pub target_slot_sec: Option<u32>,
       pub disclosure_text: String,
   }
   ```
   - `Default`: `mode: "adsense_only"`, champs texte vides, `target_slot_sec: None`.
   - Validation : `mode` dans `MONETIZATION_MODES` ; si `mode != "adsense_only"`, `target_slot_sec` (si fourni) doit être **`>= 45`** (zéro interruption du Hook 0–30 s !), et `disclosure_text` prend un défaut légal clair si vide (`"Lien affilié / partenariat en description — sans surcoût pour vous."`).
   - Ajouter `#[serde(default)] pub monetization_plan: MonetizationPlan` sur `ChannelPlanItemRecord`.
2. **Migration douce SQLite (`src/channel_plan/store.rs` + `store_items.rs`) :**
   - Dans `ChannelPlanStore::initialize()`, ajouter `ensure_item_columns()` via `PRAGMA table_info(channel_plan_items)` : si absente, `ALTER TABLE channel_plan_items ADD COLUMN monetization_plan_json TEXT NOT NULL DEFAULT '{}';`.
   - Mettre à jour `ITEM_COLUMNS`, `item_from_row`, `ItemUpsertRequest` (`monetization_plan: Option<MonetizationPlan>`) et `upsert_item`.
   - Mettre à jour `schemas/channel-plan-item-request.v1.schema.json` avec la propriété optionnelle `"monetizationPlan"`.
3. **Injection zéro-bruit au lancement (`src/channel_plan/launch.rs`) :**
   - Si `item.monetization_plan.mode == "adsense_only"` → **strictement aucun ajout** (comportement 100 % identique à aujourd'hui).
   - Si `item.monetization_plan.mode != "adsense_only"` → enrichir automatiquement le `topic-seed` (`project_skills`) créé au `launch` avec :
     - Règle d'intégration naturelle (`offer_name`, `target_slot_sec` >= 45 s, durée courte 15–25 s, jamais dans le Hook 0–30 s).
     - Mention de divulgation obligatoire (`disclosure_text`).
     - Extension vers le Skill Global `"organic_affiliate_sponsor_slot"`.

## B.2 Agrégateur d'Indices Sponsors par Niche (`creators_radar`)

1. **Nouvelle fonction pure dans `native/track-content-desktop/src/creators_radar/telemetry.rs` (ou `store_videos.rs`, garder `< 36 Ko`) :**
   - `pub struct SponsorHintSummaryItem { pub sponsor: String, pub mention_count: usize, pub creator_count: usize, pub sample_video_ids: Vec<String> }`
   - `pub struct NicheSponsorsSummary { pub channel_id: String, pub total_videos_with_sponsors: usize, pub sponsors: Vec<SponsorHintSummaryItem> }`
   - Requête SQL directe sur `radar_videos` (`WHERE account_id=?1 AND channel_id=?2 AND sponsors_json <> '[]'`), agrégation insensible à la casse, tri par `(mention_count DESC, creator_count DESC, sponsor ASC)`, `limit` par défaut `20`.
2. **Parité CLI + RPC + SSOT :**
   - CLI (`src/agent_cli/creators.rs`) : `creators sponsors summary [--channel-id <id>] [--limit <n>]`.
   - RPC (`src/ui_bridge/creators_radar.rs`) : `creators.sponsors.summary`.
   - SSOT (`src/agent_registry/catalog_cli_creators.rs` + `parity_contract_tests.rs`) : `cli.creators.sponsors.summary`.

## B.3 UI v2 Discrète dans *Plan Chaîne* (`PlannerChannelPlanView.svelte` + `channelPlan.svelte.ts`)

- Mettre à jour le type `ChannelPlanItemRecord` dans `resources/ui-v2/src/lib/channelPlan.svelte.ts` (`monetizationPlan?: MonetizationPlan` + helper `loadSponsorsSummary(channelId)`).
- Dans `resources/ui-v2/src/components/planner/PlannerChannelPlanView.svelte` (rester `< 19 Ko`, 0 `<form>`, 100 % `tokens.css`) :
  - Par défaut (`adsense_only`) : **aucun bruit visuel** sur les cartes.
  - Si `mode != 'adsense_only'` : afficher une petite puce discrète (`Affilié · <offerName>` ou `Sponsor · <offerName>`).
  - Ajouter un panneau repliable **`Monétisation optionnelle (Indices sponsors niche)`** permettant de consulter la liste issue de `creators.sponsors.summary` et de basculer un sujet entre `AdSense seul (défaut)`, `AdSense + Affiliation` ou `AdSense + Sponsor` via `channel_plan.items.upsert`.

---

# BLOC C (LOT QRM4) — Protocole Agent, 3 Nouveaux Skills Globaux & Post-Mortem d'Épisode

*(Ne lancer aucune commande `cargo` ni `pnpm` dans ce bloc.)*

## C.1 Création des 3 Nouveaux Skills Globaux Studio (`resources/editing-studio/video-skills/`)

Créer les 3 paires `.json` + `.md` en respectant exactement le format des skills existants dans `resources/editing-studio/video-skills/` (ex. `broll_insert.json` + `.md`) et les enregistrer dans `src/editing_studio/video_montage_skills.rs` (vérifier et mettre à jour le compteur/test unitaire de `video_montage_skills.rs` et `skill_catalog.rs` si un nombre figé est asserté) :

1. **`ypp_retention_anti_slop_audit.json` + `.md` :**
   - Procédure d'auto-audit silencieux obligatoire avant de poursuivre : Hook 0–30 s (`preview capture --contact-sheet`), `editing-studio retention audit` au seuil `max_static_span_sec` de la niche, `editing-studio copyright audit` (`blocker_count == 0`, licences musique CC0/vérifiées, `syntheticDisclosureChecked` si voix/vidéo IA), zéro contournement FFmpeg/Python externe.
2. **`skill_postmortem_evolution.json` + `.md` :**
   - Procédure de clôture d'épisode : lire `active-planner receipts <project-id>` (identifier tout `autoCheck` ayant échoué au moins 1 fois) et les commentaires humains résolus/ouverts ; classer chaque leçon durable : ponctuel → `active-planner project-skills upsert`, récurrent sur la niche → `active-planner project-skills promote`, amélioration outil Studio → `editing-studio skills edit`, limite moteur → `benchmark gaps upsert` (*Capability Lab*).
3. **`organic_affiliate_sponsor_slot.json` + `.md` :**
   - Actif uniquement si `monetizationPlan.mode != "adsense_only"` : placement après `t >= 45 s` (jamais dans le Hook 0–30 s), durée 15–25 s max, transition naturelle liée au problème narratif, mention de divulgation claire à l'oral/à l'écran et en description.

## C.2 Étape de Clôture `episode_postmortem_skill_upgrade` dans `compiler.rs`

- Fichier : `native/track-content-desktop/src/niche_forge/compiler.rs`.
- Passer `STEP_SEEDS` de `18` à **`19`** étapes en insérant juste après `"human_segment_review"` (étape 17/19, `phase: "benchmark_audit"`, `requires_human_gate: false`) :
  - `step_key`: `"episode_postmortem_skill_upgrade"`
  - `title`: `"Post-mortem & évolution des Skills"`
  - `objective`: `"Capitaliser les échecs d'autoChecks et retours humains vers Skills Projet/Chaîne/Global ou Capability Lab."`
  - `allowed_commands`: `["active-planner receipts <project-id>", "active-planner project-skills upsert <project-id> <request.json>", "active-planner project-skills promote <project-id> <skill-id> <request.json>", "benchmark gaps upsert <request.json>"]`
  - `style_checks`: `non_empty_artifact` (résumé des leçons ou confirmation explicite « 0 dérive récurrente »).
- Mettre à jour dans `niche_forge/tests.rs`, `active_planner/tests.rs` et `channel_plan/e2e_multi_episode_tests.rs` toute assertion qui comparait le nombre d'étapes compilées par défaut à `18` → **`19`** (et compléter cette étape dans la boucle E2E).

## C.3 Mise à Jour de `docs/agent-first/STUDIO-FIRST-SKILL-PROTOCOL.md`

Ajouter une section **`## 3. Lois QRM — Anti-Slop YPP, Revue Configurable & Post-Mortem Continu`** résumant :
- Auto-audit silencieux Hook 0–30 s obligatoire avant assemblage complet (non bloquant humain).
- Respect strict de `reviewPolicy` (`every_5min` / `custom_interval` / `full_auto_end_review` + `fullAutoKeepInitialAngleGate`).
- Conversion systématique des remarques horodatées en lot via `active-planner apply-review-batch`.
- Intégration affiliation/sponsoring uniquement si activée dans `monetizationPlan` (`t >= 45 s`, divulgation obligatoire).
- Post-mortem obligatoire `episode_postmortem_skill_upgrade` avant export final.

## C.4 Tests Hors-Ligne Groupés (Écrits dans les Blocs A, B et C)

1. **`src/active_planner/review_policy.rs` (`#[cfg(test)]`) :**
   - Cascade 3 niveaux (`global` → `channel` → `project`).
   - Mode `full_auto_end_review` Option 1 (`fullAutoKeepInitialAngleGate: true` garde la porte `idea_angle_selection`) vs Option 2 (`false` supprime la porte `idea_angle_selection`), tout en conservant 100 % des `auto_checks` QG1/QRM1 bloquants.
   - `MissionPacket` reste `<= 6 000` octets avec `reviewPolicy`.
2. **`src/active_planner/review_batch.rs` (`#[cfg(test)]`) :**
   - Un lot de 4 commentaires horodatés SQLite (1 `timeline_fix`, 1 `project_skill`, 1 `niche_skill`, 1 `software_gap`) produit exactement : étape rouverte/insérée, Skill Projet créé, Skill Chaîne promu et gap enregistré dans `CapabilityLabStore`.
3. **`src/channel_plan/tests.rs` & `src/creators_radar/tests.rs` :**
   - Rétrocompatibilité 100 % `adsense_only` (zéro règle affiliée injectée au `launch`).
   - Rejet si `targetSlotSec < 45` sur un mode affilié/sponsor ; injection automatique de la règle + divulgation + `organic_affiliate_sponsor_slot` au `launch` si valide.
   - Agrégation `sponsors_summary` sur `radar_videos.sponsors_json`.
4. **`src/editing_studio/video_montage_skills.rs` :**
   - Vérification que les 3 nouveaux Skills Globaux (`ypp_retention_anti_slop_audit`, `skill_postmortem_evolution`, `organic_affiliate_sponsor_slot`) sont chargés et découvrables.

---

# BLOC D — Passe Unique de Vérification, Correction Groupée, Gate 6/6 & Rapport

*(Exécuter UNIQUEMENT après la fin complète des Blocs A, B et C — vérifier d'abord que l'application Desktop est fermée.)*

1. **Diagnostic rapide & correction groupée (1 seule boucle de fix) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests`
   - Corriger ensemble toutes les erreurs TypeScript/Svelte/Rust avant de lancer la porte complète.
2. **Contrôle intégrité & hygiène :**
   - `git diff --name-only` confirmant `0` modification sur les 11 fichiers protégés.
   - `0 #[allow(dead_code)]`, `0 Command::new`, `0 <form>` sous `components/planner/`, `0` couleur hex ajoutée en UI v2, tailles exactes via `Get-Item`.
3. **1 SEULE exécution de `Invoke-MaintenanceGate.ps1` complet (6/6 sans `-SkipTests`) :**
   - `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`
   - Exiger **`Overall Status: PASS (FAIL: 0, WARN: 0)`** (couvre Hygiène, Modularité, Check, Clippy `-D warnings`, tous les tests Rust dont `no_unprotected_commands` + `zero_isolated_tools_contract` + `parity_contract_tests`, et `pnpm check & build`).
4. **1 SEULE compilation binaire debug + 4 smoke tests CLI réels :**
   - `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
   - `target/debug/track-content-desktop.exe --compact active-planner review-policy get --scope global`
   - `target/debug/track-content-desktop.exe --compact creators sponsors summary`
   - `target/debug/track-content-desktop.exe --compact editing-studio skills list video_montage`
   - `target/debug/track-content-desktop.exe --compact active-planner next` *(relever la taille exacte en octets `<= 6 000`)*.
5. **Rédiger `native/track-content-desktop/docs/quality-retention-monetization/LOT-QRM234-REPORT.md`** avec :
   - Tableau des fichiers créés/modifiés + tailles exactes en octets.
   - Preuve d'intégrité des 11 fichiers protégés.
   - Résultats exacts de `Invoke-MaintenanceGate.ps1` 6/6, `cargo build`, les 4 smoke tests CLI et la taille exacte de `active-planner next`.
