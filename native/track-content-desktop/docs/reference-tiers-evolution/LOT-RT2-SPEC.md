# LOT-RT2-SPEC — Correctifs d'Audit RT1 (Étape 0) & Expérience Visuelle Tri-Pôles UI v2 (`Forge & Skills` + `Hub Créateurs`)

Date : 2026-12-15  
Plan directeur : `native/track-content-desktop/docs/reference-tiers-evolution/MASTER-PLAN.md`  
Protocole agent : `native/track-content-desktop/docs/agent-first/REFERENCE-TIERS-PROTOCOL.md`  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/reference-tiers-evolution/LOT-RT2-REPORT.md`

---

## 0. Fichiers Protégés, Budgets & Garde-fous Absolus

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

### 0.2 Plafonds de Modularité & Hygiène
- **0 fichier Rust `> 204 800` octets**, **0 fichier UI v2 source `> 46 080` octets**.
- Budgets cibles du Lot RT2 :
  - `resources/ui-v2/src/lib/referenceTiers.ts` *(nouveau)* : **`< 6 000` o**
  - `resources/ui-v2/src/lib/creatorsRadar.svelte.ts` : **`< 18 000` o**
  - `resources/ui-v2/src/lib/activePlanner.svelte.ts` : **`< 30 000` o**
  - `resources/ui-v2/src/components/planner/PlannerReferenceTriTierBoard.svelte` *(nouveau)* : **`< 16 000` o**
  - `resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` : **`< 16 000` o**
  - `resources/ui-v2/src/styles/planner-niche-forge.css` : **`< 15 000` o**
  - `resources/ui-v2/src/components/production/CreatorsRadarView.svelte` : **`< 34 000` o**
- **0 `<form>`** dans `components/planner/*` (vérifié par `benchmark_e2e_tests.rs`).
- **0 couleur hexadécimale codée en dur** (`#...`) dans tous les fichiers créés/modifiés (100 % jetons `tokens.css` Clair & Sombre).
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`**, **0 mojibake UTF-8**, **`svelte-check` à `0 errors and 0 warnings`**.

---

## 1. Étape 0 — Les 3 Micro-Correctifs de l'Audit RT1 (Rust, Bloquants)

Appliquer ces 3 correctifs chirurgicaux avant d'attaquer l'UI v2 :

### 1.1 Correctif 1 (CRITIQUE) — Support `"boolean"` dans `validate_schema_value` (`src/creators_radar/store.rs`)
- **Cause constatée :** `schemas/creators-creator-update-request.v1.schema.json` déclare `clear_cadence_target` et `clearCadenceTarget` avec `"type": "boolean"`, mais `validate_schema_value` dans `src/creators_radar/store.rs` n'accepte que `"object"`, `"string"` et `"integer"` (`_ => false`), rejetant tout appel avec `clearCadenceTarget: true`.
- **Correction exacte :**
  1. Dans `src/creators_radar/store.rs::validate_schema_value`, ajouter la branche :
     ```rust
     "boolean" => value.is_boolean(),
     ```
  2. Dans `src/creators_radar/tests.rs::update_creator_reclassifies_tier_and_recomputes_freshness_preserving_videos_and_patterns`, ajouter une vérification explicite :
     - mettre à jour le créateur avec `{"cadenceTargetDays": 14}` → asserter `updated.cadence_target_days == Some(14)` ;
     - mettre à jour ensuite avec `{"clearCadenceTarget": true}` → asserter `cleared.cadence_target_days.is_none()`.

### 1.2 Correctif 2 (HAUT) — Compteur `failedCount` exact sur échec `update_creator` dans `import_channels_batch` (`src/niche_forge/store.rs`)
- **Cause constatée :** dans `src/niche_forge/store.rs::import_channels_batch`, `existing += 1;` est exécuté avant l'appel à `self.creators.update_creator(...)`. En cas d'`Err(error)`, l'item sort avec `status: "failed"`, mais `existing_count` est incrémenté au lieu de `failed_count`.
- **Correction exacte :**
  1. Retirer le `existing += 1;` placé avant le `if has_tier_update`.
  2. Incrémenter `existing += 1;` uniquement dans `Ok(updated) => { existing += 1; ... }` et dans la branche `else { existing += 1; ... }`.
  3. Incrémenter `failed += 1;` dans `Err(error) => { failed += 1; batch_item(input, "failed", None, Some(error.message)) }`.
  4. Dans `src/niche_forge/tests.rs::import_batch_applies_tier_on_new_and_existing_creators` (ou un test frère), ajouter un cas où le batch passe un `referenceTier` invalide (ex. `"invalid_tier"`) sur un créateur déjà existant et asserter `report.failed_count == 1` et `report.existing_count == 0`.

### 1.3 Correctif 3 (MOYEN) — Parité SSOT complète, cible cadence dynamique & alias RPC `"tier"`
1. **`src/agent_registry/catalog_cli_creators.rs` :**
   - `cli.creators.add` : enrichir `summary` et `keywords` avec `"tier"`, `"cadence"`, `"lang"`, `"tri-poles"`.
   - `cli.creators.videos.list` : mettre à jour `command_template` en :
     `"creators videos list [--tab followed|outliers|discovery|to_study] [--creator-id <id>] [--tier local_leaders|us_vanguard|rising_challengers] [--published-within-days <n>] [--include-shorts] [--limit <n>]"` et ajouter `"tier"`, `"recent"`, `"fraicheur"` dans `keywords`.
   - `cli.creators.discover` : mettre à jour `command_template` en :
     `"creators discover <query> [--max-results <n>] [--tier local_leaders|us_vanguard|rising_challengers] [--lang <code-lang>] [--max-subs <n>] [--published-within-days <n>]"` et ajouter `"tier"`, `"croissance"`, `"rising"` dans `keywords`.
2. **`src/agent_registry/catalog_cli_niche_forge.rs` :**
   - `cli.niche_forge.study_pack` : mettre à jour `command_template` en :
     `"niche-forge study-pack [--channel-id <id>] [--max-videos-per-creator <n>] [--window-days <n>] [--include-stale]"` et `example_invocation` en `"track-content-desktop niche-forge study-pack --max-videos-per-creator 8 --window-days 180"`.
   - `cli.niche_forge.channels.import_batch` : mentionner dans `summary` le classement optionnel par pôle (`referenceTier`, `marketLang`, `cadenceTargetDays`).
3. **`src/creators_radar/telemetry.rs::build_health_report` :**
   - Dans le bloc `slow_us_vanguard_creators`, remplacer `<= 7 j.` codé en dur par :
     ```rust
     let target_days = creator.cadence_target_days.unwrap_or(7);
     ...
     reason: format!("Cadence médiane {med_txt} supérieure à la cible <= {target_days} j."),
     ```
4. **`src/ui_bridge/creators_radar.rs` (`creators.videos.list`) :**
   - Étendre la lecture de `reference_tier` à `optional_string(params, &["referenceTier", "reference_tier", "tier"])?` pour être strictement symétrique avec `creators.discover`.

---

## 2. Étape 1 — Module Pur Partagé & Mise à Jour des Stores Svelte 5

### 2.1 Nouveau Module Pur `resources/ui-v2/src/lib/referenceTiers.ts` (`< 6 Ko`)
Créer un module TypeScript pur sans rune ni effet de bord, partagé entre `Forge & Skills` et `Hub Créateurs` :

1. **Types stricts alignés 1:1 avec le JSON Rust (`camelCase`) :**
   - `export type ReferenceTier = 'local_leaders' | 'us_vanguard' | 'rising_challengers';`
   - `export type FreshnessStatus = 'fresh' | 'slow' | 'stale' | 'unknown';`
   - `export const REFERENCE_TIERS: readonly ReferenceTier[] = ['local_leaders', 'us_vanguard', 'rising_challengers'];`
   - `export interface TierHealthSummary { tier: ReferenceTier; targetMin: number; total: number; fresh: number; slow: number; stale: number; unknown: number; defaultCadenceDays: number; meetsTarget: boolean; }`
   - `export interface CreatorHealthAlert { creatorId: string; title: string; referenceTier: ReferenceTier; marketLang: string; daysSinceLastUpload: number | null; medianUploadIntervalDays: number | null; freshnessStatus: FreshnessStatus; reason: string; }`
   - `export interface RadarHealthReport { accountId: string; channelId: string; channelName: string; nicheTopic: string; evaluatedAtMs: number; totalCreators: number; freshCount: number; slowCount: number; staleCount: number; unknownCount: number; tiers: TierHealthSummary[]; staleCreators: CreatorHealthAlert[]; slowUsVanguardCreators: CreatorHealthAlert[]; readyForTriTierSynthesis: boolean; recommendations: string[]; }`
   - `export interface CreatorUpdatePatch { referenceTier?: ReferenceTier; marketLang?: string; cadenceTargetDays?: number; clearCadenceTarget?: boolean; subscriberCount?: number; title?: string; notes?: string; }`
   - `export interface StaleCreatorNotice { creatorId: string; title: string; referenceTier: ReferenceTier; lastUploadAtMs: number | null; medianUploadIntervalDays: number | null; }`
   - `export interface StudyTierCoverage { localLeadersCount: number; usVanguardCount: number; risingChallengersCount: number; readyForTriTierSynthesis: boolean; }`
   - `export interface StudyTierGroups { localCalibrationCreatorIds: string[]; usVanguardCreatorIds: string[]; risingSignalsCreatorIds: string[]; }`
2. **Helpers purs de libellés & formatage FR :**
   - `normalizeTier(raw?: string | null): ReferenceTier` (repli sûr `'us_vanguard'`).
   - `normalizeFreshness(raw?: string | null): FreshnessStatus` (repli sûr `'unknown'`).
   - `defaultLangForTier(tier: ReferenceTier): string` (`local_leaders` → `'fr'`, autres → `'en'`).
   - `defaultCadenceForTier(tier: ReferenceTier): number` (`local_leaders` → `21`, `us_vanguard` → `7`, `rising_challengers` → `14`).
   - `tierTitle(tier: ReferenceTier): string` :
     - `'local_leaders'` → `'1. Marché Cible (FR)'`
     - `'us_vanguard'` → `'2. Avant-Garde US'`
     - `'rising_challengers'` → `'3. En Croissance'`
   - `tierShortLabel(tier: ReferenceTier): string` : `'Marché FR'` | `'Avant-Garde US'` | `'En Croissance'`.
   - `tierBadgeCode(tier: ReferenceTier): string` : `'FR'` | `'US'` | `'Croissance'`.
   - `tierSubtitle(tier: ReferenceTier): string` :
     - `'local_leaders'` → `'Ton, langue & titres FR · ≤ 21 j'`
     - `'us_vanguard'` → `'Qualité, motion & rythme · cible ≤ 7 j'`
     - `'rising_challengers'` → `'Traction récente sans notoriété · ≤ 14 j'`
   - `freshnessLabel(status: FreshnessStatus): string` : `'Frais'` | `'Lent'` | `'Dormant'` | `'Non synchro'`.
   - `freshnessTone(status: FreshnessStatus): 'ok' | 'warn' | 'err' | 'idle'` (`fresh` → `'ok'`, `slow` → `'warn'`, `stale` → `'err'`, `unknown` → `'idle'`).
   - `formatCadenceDays(days: number | null | undefined): string` (ex. `6.5` → `'6,5 j'`, `7` → `'7 j'`, `null` → `'—'`).
   - `formatRelativeDays(publishedAtMs: number | null | undefined, nowMs = Date.now()): string` (ex. `0` → `'—'`, `< 1 j` → `'Aujourd’hui'`, `5 j` → `'il y a 5 j'`, `>= 60 j` → `'il y a X mois'`).
   - `formatVelocity(score: number | null | undefined): string` (ex. `4.2` → `'×4,2'`).

### 2.2 Mise à Jour de `resources/ui-v2/src/lib/creatorsRadar.svelte.ts` (`< 18 Ko`)
1. Importer les types depuis `./referenceTiers`.
2. Étendre `CreatorsRadarSummary` avec les 6 nouveaux compteurs optionnels/numériques (`localLeadersCount`, `usVanguardCount`, `risingChallengersCount`, `freshCreatorCount`, `slowCreatorCount`, `staleCreatorCount`).
3. Étendre `RadarCreator` avec les 9 nouveaux champs (`referenceTier: ReferenceTier`, `marketLang: string`, `cadenceTargetDays: number | null`, `lastUploadAtMs: number | null`, `medianUploadIntervalDays: number | null`, `uploadsLast30d: number`, `uploadsLast90d: number`, `freshnessStatus: FreshnessStatus`, `growthVelocityScore: number`).
4. Ajouter sur `CreatorsRadarStore` :
   - `health = $state<RadarHealthReport | null>(null);`
   - `selectedTierFilter = $state<ReferenceTier | ''>('');`
   - `recentOnly90d = $state(false);`
   - `updatingCreatorId = $state('');`
   - Dans `switchChannel` : réinitialiser `this.health = null; this.selectedTierFilter = ''; this.recentOnly90d = false;`.
   - Dans `loadAll` : charger en parallèle `bridge.call<RadarHealthReport>('creators.health', params)` et assigner `this.health = health`.
   - Dans `loadVideos` : passer `referenceTier: this.selectedTierFilter || undefined` et `publishedWithinDays: this.recentOnly90d ? 90 : undefined` à `creators.videos.list`.
   - Étendre `addCreator(channelInput: string, options?: { notes?: string; referenceTier?: ReferenceTier; marketLang?: string; cadenceTargetDays?: number })` : envoyer `reference_tier`, `market_lang`, `cadence_target_days` (uniquement si renseignés) dans `request` de `creators.add`.
   - Ajouter `async updateCreator(creatorId: string, patch: CreatorUpdatePatch): Promise<RadarCreator | null>` : appelle `creators.update` avec `{ ...this.channelParams, creatorId, request: { ... } }` (en convertissant `patch` en champs camelCase/snake_case valides selon `creators-creator-update-request.v1.schema.json`), pose `updatingCreatorId`, affiche `this.notice = 'Référence mise à jour.'` et recharge `loadAll({ quiet: true })`.
   - Étendre `discover(query: string, options?: { tier?: ReferenceTier | ''; lang?: string; maxSubs?: number; publishedWithinDays?: number })` : transmettre `tier`, `lang`, `maxSubs`, `publishedWithinDays` (quand définis) à `creators.discover`.

### 2.3 Mise à Jour de `resources/ui-v2/src/lib/activePlanner.svelte.ts` (`< 30 Ko`)
1. Importer `ReferenceTier`, `RadarHealthReport`, `StaleCreatorNotice`, `StudyTierCoverage`, `StudyTierGroups`, `CreatorUpdatePatch`, `FreshnessStatus` depuis `./referenceTiers`.
2. Étendre le type de créateur Forge (`ForgeCreator` / `StudyCreatorBundle.creator`) pour exposer les 9 nouveaux champs (`referenceTier`, `marketLang`, `cadenceTargetDays`, `lastUploadAtMs`, `medianUploadIntervalDays`, `uploadsLast30d`, `uploadsLast90d`, `freshnessStatus`, `growthVelocityScore`), et étendre `NicheStudyPack` avec `windowDaysApplied?: number`, `includeStale?: boolean`, `staleCreatorsExcluded?: StaleCreatorNotice[]`, `tierCoverage?: StudyTierCoverage`, `tierGroups?: StudyTierGroups`.
3. Ajouter sur le store `activePlanner` :
   - `creatorsHealth = $state<RadarHealthReport | null>(null);`
   - `syncingCreators = $state(false);`
   - `updatingCreatorId = $state('');`
   - Réinitialiser `this.creatorsHealth = null;` lors du changement de chaîne.
   - Dans le chargement Forge (`loadForge` / méthode qui appelle `niche_forge.study_pack` et `creators.list`) :
     - Appeler `niche_forge.study_pack` avec `{ ...channelParams, maxVideosPerCreator: 8, windowDays: 180 }`.
     - Appeler `creators.health` en parallèle et stocker dans `this.creatorsHealth`.
   - Étendre `importChannelsBatch(rawText: string, syncAfter: boolean, options?: { referenceTier?: ReferenceTier; marketLang?: string; cadenceTargetDays?: number })` pour passer `referenceTier`, `marketLang` et `cadenceTargetDays` dans `request` de `niche_forge.channels.import_batch`.
   - Ajouter `async updateForgeCreator(creatorId: string, patch: CreatorUpdatePatch): Promise<boolean>` : appelle `creators.update`, recharge le contexte Forge (`creators.list`, `creators.health`, `niche_forge.study_pack`) et retourne `true` si OK.
   - Ajouter `async syncForgeCreators(): Promise<void>` : pose `syncingCreators = true`, appelle `creators.sync`, puis recharge le contexte Forge (`creators.list`, `creators.health`, `niche_forge.study_pack`).
   - Ajouter `async removeForgeCreator(creatorId: string): Promise<void>` : appelle `creators.remove`, puis recharge le contexte Forge.

---

## 3. Étape 2 — Expérience Visuelle Tri-Pôles dans `Planificateur → Forge & Skills`

### 3.1 Nouveau Composant `resources/ui-v2/src/components/planner/PlannerReferenceTriTierBoard.svelte` (`< 16 Ko`)
**Contraintes strictes :** **0 `<form>`**, **0 couleur hex**, **0 warning `svelte-check`**, 100 % `tokens.css` Clair & Sombre.

Structure visuelle et interactions (lisibles en 3 secondes) :
1. **Bandeau Santé des Références (`.pnf-health-bar`) :**
   - Titre + compteur global (`{total} chaîne(s)`) + 3 pastilles sémantiques :
     - `Frais` (`var(--success)`) · `{freshCount}`
     - `Lent` (`var(--warning)`) · `{slowCount}`
     - `Dormant` (`var(--error)`) · `{staleCount}`
   - Badge synthèse : `Tri-Pôles prêt` (si `health?.readyForTriTierSynthesis`) ou `Tri-Pôles à compléter`.
   - Bouton action 1-clic : **`Synchroniser cadences`** (`activePlanner.syncForgeCreators()`, désactivé si `locked || syncingCreators`).
2. **Encart discret recommandations / dormants (uniquement si utile) :**
   - Si `staleCount > 0` ou `(studyPack?.staleCreatorsExcluded?.length ?? 0) > 0` : bandeau `warn` compact expliquant que les chaînes `Dormant` sont exclues automatiquement de la synthèse de style (`--window-days 180`) et listant leurs noms.
   - Si `!health?.readyForTriTierSynthesis && health?.recommendations.length` : afficher jusqu'à 2 recommandations prioritaires sur une ligne compacte.
3. **Grille Tri-Pôles 3 colonnes (`.pnf-tiers-grid`) :**
   Boucle sur `REFERENCE_TIERS` (`local_leaders`, `us_vanguard`, `rising_challengers`) :
   - **En-tête de colonne :**
     - Titre (`1. Marché Cible (FR)` / `2. Avant-Garde US` / `3. En Croissance`), sous-titre de rôle stratégique.
     - Pilule compteur `{activeCount}/{targetMin}` (`ok` si `meetsTarget`, `warn` sinon).
   - **Liste des cartes créateurs du pôle :**
     - Chaque créateur fusionne les données de `activePlanner.creators` (tous les créateurs, y compris `stale` pour pouvoir les voir/remplacer) et le `StudyCreatorBundle` correspondant (nombre de vidéos étalons et de patterns).
     - Affichage compact sur chaque carte :
       - Pastille de fraîcheur (`dot-ok`, `dot-warn`, `dot-err`, `dot-idle`) avec `title` explicite (*« Frais · Dernière vidéo : il y a 4 j · Médiane : 6,5 j · 4 vidéos / 30 j »*).
       - Avatar ou initiale + nom de chaîne + `@handle`.
       - Rangée métriques :
         - Médiane cadence (`6,5 j` ou `—`),
         - Âge dernière vidéo (`il y a 4 j`),
         - Si `referenceTier === 'rising_challengers'` et `growthVelocityScore >= 1.5` : badge d'élan **`×4,2`** (`var(--accent)`),
         - Si `freshnessStatus === 'stale'` : badge **`Dormant · exclu`**,
         - Compteur `{videoCount} étalons · {patternCount} pat.` (si présents).
       - **Actions éclair 1-clic (zéro formulaire) :**
         - Barre discrète de 3 mini-boutons de pôle (`FR` · `US` · `↗`) où le pôle actuel est actif ; cliquer un autre pôle appelle immédiatement `activePlanner.updateForgeCreator(creator.creatorId, { referenceTier: targetTier, marketLang: defaultLangForTier(targetTier) })` (sans perdre vidéos ni patterns).
         - Bouton discret `×` (`aria-label="Retirer {creator.title}"`, désactivé si `locked`) avec confirmation 2e clic inline (état `confirmRemoveId`) pour éviter toute suppression accidentelle.
   - **État vide par colonne :** message court et précis (ex. *« Aucune chaîne FR active — sélectionnez « Marché FR » ci-dessus pour en importer 3 à 5. »*).

### 3.2 Mise à Jour de `PlannerNicheForgeView.svelte` (`< 16 Ko`) & `planner-niche-forge.css` (`< 15 Ko`)
1. Dans la **Zone express** de `PlannerNicheForgeView.svelte` :
   - Ajouter un **sélecteur segmenté 3 pôles** (`role="radiogroup" aria-label="Pôle de destination de l'import"`) :
     - `[ 1. Marché FR ]` · `[ 2. Avant-Garde US (≤ 7j) ]` · `[ 3. En Croissance ]` (par défaut `'us_vanguard'`).
   - Ajouter une entrée numérique compacte optionnelle `Cadence cible (j)` (`min="1" max="90"`, placeholder auto selon le pôle : `21`, `7`, `14`) — toujours sans `<form>`.
   - Transmettre `{ referenceTier: selectedImportTier, marketLang: defaultLangForTier(selectedImportTier), cadenceTargetDays: parsedCadence }` à `activePlanner.importChannelsBatch(rawText, syncAfter, ...)`.
   - Mettre à jour `copyStudyPack()` pour copier `track-content-desktop niche-forge study-pack --window-days 180`.
2. Remplacer la section statique *Constellation / Créateurs étudiés* par `<PlannerReferenceTriTierBoard />`.
3. Dans `resources/ui-v2/src/styles/planner-niche-forge.css` :
   - Ajouter les classes `.pnf-tier-picker`, `.pnf-health-bar`, `.pnf-tiers-grid` (`grid-template-columns: repeat(3, minmax(0, 1fr))`), `.pnf-tier-col`, `.pnf-tier-card`, `.pnf-fresh-dot` (`--success`, `--warning`, `--error`, `--text-muted`), `.pnf-velocity-badge`, `.pnf-move-row`, et les règles responsives (`<= 1120px` → 2 colonnes, `<= 740px` → 1 colonne).
   - **Vérifier `0` couleur hex** (`rg "#[0-9a-fA-F]{3,8}"` → 0 résultat) : utiliser exclusivement les jetons `var(--bg-*)`, `var(--text-*)`, `var(--separator)`, `var(--accent*)`, `var(--success*)`, `var(--warning*)`, `var(--error*)`.

---

## 4. Étape 3 — Enrichissement Tri-Pôles de `Nouvelle Production → Hub Créateurs` (`CreatorsRadarView.svelte`)

Garder `CreatorsRadarView.svelte` `< 34 Ko`, 100 % `tokens.css`, **0 warning `svelte-check`** :

1. **Résumé santé Tri-Pôles compact dans l'en-tête :**
   - À côté du compteur `{creatorCount} créateur(s) suivi(s)`, afficher une mini-barre de pilules :
     `FR {localLeadersCount} · US {usVanguardCount} · Croissance {risingChallengersCount}` + indicateur `Dormants` si `staleCreatorCount > 0`.
2. **Sélecteur de pôle sur l'ajout rapide d'une chaîne (`+ Suivre une chaîne`) :**
   - Ajouter un `<select aria-label="Pôle de référence">` compact (`1. Marché FR`, `2. Avant-Garde US`, `3. En Croissance`) dans le bloc d'ajout rapide, et passer `{ referenceTier: addCreatorTier, marketLang: defaultLangForTier(addCreatorTier) }` à `creatorsRadar.addCreator(...)`.
3. **Filtres Tri-Pôles + Récents `< 90 j` au-dessus de la grille vidéo (`.filter-row`) :**
   - Ajouter une rangée de 4 pilules de filtre `[ Tous | Marché FR | Avant-Garde US | En Croissance ]` liées à `creatorsRadar.selectedTierFilter` (clic → met à jour `selectedTierFilter`, réinitialise `selectedCreatorFilterId` si le créateur n'appartient pas au pôle sélectionné, et relance `creatorsRadar.loadVideos()`).
   - Ajouter une bascule checkbox/pilule **`Récents < 90 j`** liée à `creatorsRadar.recentOnly90d` (changement → relance `creatorsRadar.loadVideos()`).
4. **Puces créateurs (`creator-strip`) enrichies :**
   - Filtrer ou afficher un badge court `[FR]` / `[US]` / `[↗]` + pastille de fraîcheur (`dot-ok` / `dot-warn` / `dot-err`) + `title` détaillant cadence médiane et âge de la dernière vidéo.
5. **Cartes vidéo (`video-card`) enrichies :**
   - Résoudre le créateur associé via une `Map<string, RadarCreator>` dérivée (`creatorsById`).
   - Afficher dans `.video-meta` :
     - Badge discret de pôle (`FR`, `US`, `Croissance`) si la vidéo provient d'un créateur suivi,
     - Âge relatif exact (`formatRelativeDays(video.publishedAtMs)`),
     - Si le créateur est `rising_challengers` et `growthVelocityScore >= 1.5` : badge vélocité `Élan ×4,2`.
6. **Barre Découverte ciblée (onglet `discovery`) :**
   - Ajouter 3 contrôles compacts dans `.discovery-form` :
     - Pôle cible (`Tous pôles`, `En Croissance (≤ 150K abos)`, `Avant-Garde US`, `Marché FR`),
     - Langue (`Auto`, `FR`, `EN`),
     - Fenêtre (`90 derniers jours`, `30 derniers jours`, `180 derniers jours`, `Toutes dates`).
   - Les transmettre à `creatorsRadar.discover(queryInput, { tier, lang, publishedWithinDays })`.

---

## 5. Étape 4 — Contrats de Parité, Tests Statiques & Portes de Validation (`--jobs 2`)

1. **`native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` :**
   Ajouter dans `expected_paths` :
   - `"resources/ui-v2/src/lib/referenceTiers.ts"`
   - `"resources/ui-v2/src/components/planner/PlannerReferenceTriTierBoard.svelte"`
2. **`native/track-content-desktop/src/active_planner/benchmark_e2e_tests.rs` :**
   Ajouter `"components/planner/PlannerReferenceTriTierBoard.svelte"` dans la liste des fichiers contrôlés par le test statique UI v2 (`0 <form>`, `0` couleur hex, `< 45 Ko`).
3. **Exécuter séquentiellement toutes les portes (ne jamais paralléliser Cargo) :**
   1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (`svelte-check found 0 errors and 0 warnings`)**
   2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
   3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **code 0 (0 warning)**
   4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 creators_radar -- --test-threads=1`
   5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 niche_forge -- --test-threads=1`
   6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1`
   7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 active_planner -- --test-threads=1`
   8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1`
   9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**
   10. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0** (binaire debug natif à jour avec les correctifs Étape 0 et le nouveau `dist/` embarqué).
4. **Rédiger `native/track-content-desktop/docs/reference-tiers-evolution/LOT-RT2-REPORT.md` :**
   - Preuve de correction des 3 défauts RT1 (Étape 0 + assertions ajoutées).
   - Tableau exact des fichiers créés/modifiés avec taille exacte en octets (preuve 0 fichier protégé touché, 0 UI v2 > 45 Ko, 0 Rust > 200 Ko, 0 `<form>` sous `planner/`, 0 hex, 0 mojibake).
   - Résultats exacts des 10 portes de validation (dont **`0 errors and 0 warnings`** de `svelte-check`).
   - `git status --short` (sans commit automatique avant audit Cloud).
