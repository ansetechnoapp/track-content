# LOT-SK2-SPEC — Hub Skills Unifié (`skills_hub`), Rendu Markdown Propre, Simulateur Cascade 6 Ko, Correctifs `TabSkills`/`StudioSkillModals` & Vérification Unique Groupée (SK1 + SK2)

Date : 2026-12-18  
Plan directeur : [MASTER-PLAN.md](MASTER-PLAN.md)  
Prérequis déjà présents dans le worktree : code **Lot SK1** (`workflow_delivery_skills.rs`, `skills_export.rs`, 34 skills sur 5 sections, `not_when_fr`, `entry_command`, RPC `studio.skills.sync_agent_standard`).  
Mode d'exécution obligatoire : **2 Vagues Code-Only pour SK2 (0 `cargo` / 0 `pnpm` pendant l'écriture) → UNE SEULE Passe de Vérification & Exécution Finale couvrant SK1 + SK2 ensemble.**  
Rapport combiné obligatoire en fin de tâche : `native/track-content-desktop/docs/skills-evolution/LOT-SK12-REPORT.md`

---

## 0. Garde-Fous Non Négociables

1. **Fichiers STRICTEMENT PROTÉGÉS (0 diff autorisé) :**
   - `native/track-content-desktop/Cargo.toml`
   - `native/track-content-desktop/Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json`
   - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage.rs`
   - `native/track-content-desktop/src/editing_studio/text_audio.rs`
   - `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
   - `scripts/bridge-watch.ps1`
2. **Design System, Sécurité & Modularité :**
   - **0 dépendance npm ajoutée** (le parseur Markdown `MarkdownView.svelte` est 100 % Svelte/TS pur).
   - **0 `{@html}` non sanitisé** : `MarkdownView.svelte` rend exclusivement des nœuds Svelte typés (`{#each}` sur blocs/segments).
   - **100 % variables CSS `tokens.css`** (Clair & Sombre) : **0 couleur hex/rgba codée en dur** dans les fichiers ajoutés ou modifiés.
   - **0 mojibake UTF-8** et **0 émoji brut** en guise d'icône d'action (`<Icon ... />` partout ; vérifier les noms d'icônes réels dans `Icon.svelte` avant usage).
   - **Budgets de taille stricts :**
     - `resources/ui-v2/src/lib/skillsHub.svelte.ts` `< 15 000` o
     - `resources/ui-v2/src/components/common/MarkdownView.svelte` `< 9 000` o
     - `resources/ui-v2/src/components/skills/SkillsHubScreen.svelte` `< 18 000` o
     - `resources/ui-v2/src/components/skills/SkillsHubDetailPanel.svelte` `< 18 000` o
     - `resources/ui-v2/src/components/skills/SkillsCascadeSimulator.svelte` `< 16 000` o
     - `resources/ui-v2/src/styles/skills-hub.css` `< 14 000` o
     - **0 fichier UI v2 `> 46 080` o (45 Ko)** et **0 fichier Rust `> 204 800` o (200 Ko)**.
   - **0 `#[allow(dead_code)]`** ajouté.

---

## VAGUE 1 (Code-Only) — Contrats Types, Store `skillsHub.svelte.ts`, `MarkdownView.svelte` & Correctifs `TabSkills`/`StudioSkillModals`

*(Aucune commande `cargo` ni `pnpm` pendant les Vagues 1 et 2.)*

### SK2.1 — Contrats TypeScript & Enregistrement de l'écran dédié `skills_hub`
1. **`native/track-content-desktop/resources/ui-v2/src/lib/types.ts` :**
   - Ajouter `'skills_hub'` dans `export type ScreenId`.
   - Exporter :
     ```ts
     export type SkillSectionId =
       | 'video_montage'
       | 'text_motion'
       | 'audio'
       | 'visual_research'
       | 'workflow_delivery';
     ```
   - Enrichir `SkillItem` (champs optionnels rétrocompatibles) :
     ```ts
     not_when_fr?: string;
     entry_command?: string;
     is_user_managed?: boolean;
     ```
2. **`native/track-content-desktop/resources/ui-v2/src/lib/activePlanner.svelte.ts` :**
   - Enrichir `GlobalSkillHintDigest` :
     ```ts
     notWhen?: string;
     entryCommand?: string;
     ```
3. **Enregistrement canonique de l'écran `'skills_hub'` (copie exacte du schéma validé de `'governance'`) :**
   - `resources/ui-v2/src/lib/catalog.ts` : ajouter `skills_hub: { label: 'Hub Skills', icon: 'book' }` (ou une icône vérifiée dans `Icon.svelte`) dans `SCREEN_META`, puis `'skills_hub'` dans `SCREEN_ORDER` et `MAIN_WORKSPACE_SCREENS`.
   - `resources/ui-v2/src/lib/activityBar.ts` : ajouter `case 'skills_hub':` dans le groupe `'agents'` de `drawerForScreen`.
   - `resources/ui-v2/src/components/Sidebar.svelte` : ajouter `{ id: 'skills_hub', label: 'Hub Skills', icon: 'book' }` dans `AGENT_SCREENS` (juste après `governance`).
   - `resources/ui-v2/src/App.svelte` : ajouter le chargement paresseux `const loadSkillsHubScreen = () => import('./components/skills/SkillsHubScreen.svelte');` et la branche `{:else if app.screen === 'skills_hub'} <AsyncView loader={loadSkillsHubScreen} />` (et dans `onKeydown` Escape, si `skillsHub.pendingEditSection` est actif avec `studio.skillEditModal`, le réinitialiser proprement).
   - `resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` : ajouter `'skills_hub'` à côté de `'governance'` pour qu'il soit ouvrable par `Ctrl+K`.
   - `src/ui_v2/agent_live.rs` : ajouter `"skills_hub" | "skills" => Some("skills_hub")` et `"skills_hub" => "skills_hub"` à côté des lignes `"governance"`.
   - `src/ui_v2/mod.rs` : ajouter `("skills_hub", false, true)` juste après `("governance", false, true)`.
   - `src/ui_bridge/parity_contract_tests.rs` : ajouter `'skills_hub'` dans `required_screens` et les 6 nouveaux fichiers UI v2 de SK2 dans `expected_paths`.

### SK2.2 — Store Réactif Central `resources/ui-v2/src/lib/skillsHub.svelte.ts` (`< 15 Ko`)
Créer un store Svelte 5 dédié (sans jamais modifier `state.svelte.ts` ni `studio.svelte.ts`) :
- **Constantes exportées :**
  - `SKILL_SECTIONS`: les 5 sections avec `id: SkillSectionId`, `label`, `shortLabel`, `defaultCategory` :
    - `video_montage` (*Montage vidéo*)
    - `text_motion` (*Texte & Motion*)
    - `audio` (*Audio & Voix*)
    - `visual_research` (*Recherche visuelle*)
    - `workflow_delivery` (*Gouvernance & Livraison*)
- **État réactif :**
  - `sections = $state<Partial<Record<SkillSectionId, VideoMontageSkillsPayload>>>({})`
  - `activeTab = $state<'global' | 'channel' | 'project' | 'cascade'>('global')`
  - `sectionFilter = $state<'all' | SkillSectionId>('all')`
  - `searchQuery = $state('')`
  - `selectedGlobalKey = $state<{ section: SkillSectionId; id: string } | null>(null)`
  - `selectedNicheSkillId = $state<string | null>(null)`
  - `selectedProjectSkillId = $state<string | null>(null)`
  - `pendingEditSection = $state<SkillSectionId | null>(null)` *(pont propre permettant à `TabSkills` / `StudioSkillModals` / `SkillsHubScreen` d'éditer les 5 sections sans toucher `studio.svelte.ts`)*
  - `syncingStandard = $state(false)` et `lastSyncReport = $state<SkillsSyncReport | null>(null)`
  - `cascadeStepKey = $state<string>('')`, `cascadeEffective = $state<EffectiveStepSkill | null>(null)`, `cascadeLoading = $state(false)`, `measuredMissionBytes = $state<number | null>(null)`, `measuringMission = $state(false)`
  - `loading = $state(false)`
- **Actions :**
  - `loadAllGlobalSections(force = false)`: charge les 5 sections en parallèle via `bridge.call<VideoMontageSkillsPayload>('studio.skills.list', { section })` et met à jour `sections`.
  - `reloadSection(section: SkillSectionId)`: recharge une section après CRUD et synchronise `studio.skillSections` / `studio.data.videoMontageSkills` si besoin.
  - `openCreateModal(section: SkillSectionId)` & `openEditModal(section: SkillSectionId, item: SkillItem)`:
    - Définit `this.pendingEditSection = section`.
    - Ouvre `studio.skillEditModal = { mode, item: { ... }, section: (section === 'video_montage' || section === 'text_motion' || section === 'audio') ? section : undefined }` (100 % compatible avec le type existant dans `studio.svelte.ts` protégé !).
  - `saveModalSkill(item: Partial<SkillItem>, isEdit: boolean, fallbackSection: SkillSectionId)`:
    - Résout `targetSection = this.pendingEditSection ?? fallbackSection`.
    - Appelle `studio.saveSkill(item, isEdit, targetSection)`, réinitialise `this.pendingEditSection = null`, et rafraîchit `this.reloadSection(targetSection)`.
  - `softDelete(section, id, deleted)`, `restoreAll(section)`, `hardDelete(section, id)`: délègue aux RPC `studio.skills.*` et met à jour `this.sections[section]` (ainsi que le cache `studio`).
  - `syncAgentStandard(dryRun = false)`: appelle `bridge.call<SkillsSyncReport>('studio.skills.sync_agent_standard', { dryRun })`, stocke `lastSyncReport`, et affiche un `app.notify('success', ...)` explicite (ex. `34 skills synchronisés dans .agents/skills/ (N écrits, M inchangés)`).
  - `openGlobalSkill(skillId: string)`:
    - S'assure que les 5 sections sont chargées, trouve le skill correspondant par `id` (insensible à la casse), sélectionne `activeTab = 'global'`, `sectionFilter = 'all'`, `selectedGlobalKey = { section, id: found.id }`, et appelle `app.openScreen('skills_hub')`.
  - `loadCascadeForStep(stepKey: string)`: appelle `bridge.call<EffectiveStepSkill>('active_planner.effective_skill', { projectId, stepKey })` et stocke `cascadeEffective` + réinitialise `measuredMissionBytes`.
  - `measureRealMissionBudget()`: appelle `bridge.call<{ budgetBytes?: number }>('active_planner.next', { projectId })` et stocke `measuredMissionBytes = res.budgetBytes ?? null`.

### SK2.3 — Rendu Markdown Pur `resources/ui-v2/src/components/common/MarkdownView.svelte` (`< 9 Ko`)
Créer un composant réutilisable sans aucune dépendance externe et **sans `{@html}`** :
- Parseur déterministe ligne par ligne produisant des blocs typés :
  - `heading` (niveaux 1, 2, 3),
  - `code` (blocs délimités par ` ``` `, police `var(--font-mono)` + bouton discret copier),
  - `ul` (puces `- ` / `* `) et `ol` (listes numérotées `1. `),
  - `paragraph` (paragraphes regroupés).
- Parseur inline sécurisé pour `**gras**`, `` `code` `` et `*italique*` (rendu en `<strong>`, `<code>`, `<em>`, texte brut échappé nativement par Svelte).
- Styles 100 % `tokens.css` (Clair & Sombre), prop `compact?: boolean`.

### SK2.4 — Correctifs Chirurgicaux `TabSkills.svelte` & `StudioSkillModals.svelte`
1. **`native/track-content-desktop/resources/ui-v2/src/components/studio/TabSkills.svelte` :**
   - **Élargir la prop `section`** aux 5 `SkillSectionId` (`'video_montage' | 'text_motion' | 'audio' | 'visual_research' | 'workflow_delivery'`).
   - **Purge totale du mojibake et émojis bruts :**
     - Supprimer `ð`, `ð`, `ð`, `ð` ; remplacer par `<Icon name="..." size={12} />` (vérifier les noms existants dans `Icon.svelte`, ex. `copy`, `book`, `trash`, `edit`, `info`, `globe` ou `link`, `refresh`, `plus`, `close`).
     - Supprimer les 2 fonds `rgba(...)` codés en dur (`.sk-notice.warn` et `.sk-card-cat`) → remplacer par `color-mix(in srgb, var(--warning) 14%, transparent)` et `var(--bg-elevated)` (100 % `tokens.css`).
   - **Bouton passerelle dans l'en-tête :** ajouter un petit bouton lien `Hub Skills →` (`onclick={() => app.openScreen('skills_hub')}`).
   - **Ouvrir création / édition via `skillsHub.openCreateModal(section)` / `skillsHub.openEditModal(section, item)`** (plus aucun cast cassé `as 'video_montage' | 'text_motion' | 'audio'`).
   - **Fiche dépliée enrichie :** remplacer `<pre class="sk-guide-pre">` par `<MarkdownView content={openGuideSkill.markdown_guide || openGuideSkill.summary_fr} compact />`, et afficher les blocs courts `Quand ne pas l'utiliser` (`not_when_fr`) et `Commande CLI` (`entry_command`, copiable) lorsqu'ils sont renseignés.
2. **`native/track-content-desktop/resources/ui-v2/src/components/studio/StudioSkillModals.svelte` :**
   - Supporter les 5 `SkillSectionId` (y compris `workflow_delivery: 'Nouveau skill Gouvernance & Livraison'`) en résolvant `activeSection = skillsHub.pendingEditSection ?? studio.skillEditModal?.section ?? section`.
   - **Modale de lecture (`studio.skillGuideModal`) :** remplacer `<pre class="skill-md mono">` par `<MarkdownView content={...} />`, et afficher en en-tête les encarts structurés (`use_when_fr`, `not_when_fr`, `entry_command` copiable).
   - **Modale de création / édition (`studio.skillEditModal`) :** exposer les **9 champs réels** avec `<label>` propres et validation visuelle des 6 champs obligatoires (`name_fr`, `category_fr`, `summary_fr`, `intent_fr`, `use_when_fr`, `prompt_template_fr`) + 3 champs enrichis (`not_when_fr`, `entry_command`, `markdown_guide`), et enregistrer via `skillsHub.saveModalSkill(...)`. À la fermeture / annulation, réinitialiser `skillsHub.pendingEditSection = null`.

---

## VAGUE 2 (Code-Only) — Hub Skills Unifié (`skills_hub`) & Passerelles Cliquables du Planificateur

*(Toujours 0 `cargo` / 0 `pnpm` pendant cette vague.)*

### SK2.5 — Hub Skills Unifié (niveau Codex App / Antigravity)
Créer sous `native/track-content-desktop/resources/ui-v2/src/components/skills/` + `src/styles/skills-hub.css` :
1. **`SkillsHubScreen.svelte` (`< 18 Ko`) :**
   - Au montage (`$effect`), charge `skillsHub.loadAllGlobalSections()` et, si un projet/chaîne est actif, s'assure que `activePlanner.loadForContext(...)` est chargé.
   - **En-tête épuré (cohérent avec `GovernanceScreen.svelte`) :**
     - Titre **« Hub Skills »**, pilule de niche active, compteurs live (`{totalGlobal} logiciel · {nicheCount} chaîne · {projectCount} projet`).
     - Bouton **« Vérifier sync `SKILL.md` »** (`dryRun: true`) et bouton primaire **« Synchroniser `.agents/skills/` »** (`dryRun: false`) pour exposer immédiatement les 34 skills à Codex, Claude Code et Antigravity, avec bandeau discret du dernier résultat (`lastSyncReport`).
     - Bouton **« + Nouveau skill global »** (ouvre `StudioSkillModals` sur la section filtrée ou `video_montage`).
   - **Barre d'onglets 4 vues (navigation principale) :**
     1. **Logiciel (Niveau 0)** — catalogue complet des 5 sections (`video_montage`, `text_motion`, `audio`, `visual_research`, `workflow_delivery`), pilules de filtre par section + recherche instantanée (nom, id, catégorie, `entry_command`, `use_when_fr`), liste maître à gauche + `<SkillsHubDetailPanel />` à droite.
     2. **Chaîne / Niche (Niveau 1)** — liste des `activePlanner.forgeSkills` avec phase, priorité, statut actif/inactif, règles, `autoChecks`, et **badges `Global · <slug>` cliquables** basculant directement vers le skill global correspondant.
     3. **Projet Vidéo (Niveau 2)** — liste des `activePlanner.projectSkills` du projet actif avec portée (`project` / `phase` / `step`), origine (`◆ Humain` / `Brief sujet` / `Agent`), règles ajoutées/remplacées, overrides et bouton 1-clic **« Promouvoir vers la Chaîne »** (réutilise `activePlanner.promoteProjectSkillToNiche`).
     4. **Cascade & Budget (≤ 6 Ko)** — monte `<SkillsCascadeSimulator />`.
   - Monter `<StudioSkillModals section={skillsHub.pendingEditSection ?? 'video_montage'} />` à la racine de `SkillsHubScreen.svelte` afin que les modales de création/édition fonctionnent aussi depuis l'écran Hub Skills hors Studio.
2. **`SkillsHubDetailPanel.svelte` (`< 18 Ko`) :**
   - Affiche la fiche complète d'un Skill Global sélectionné :
     - En-tête : badge portée `Niveau 0 · Logiciel`, badge section, badge `Personnalisé` / `Intégré`, titre + `id` en monospace.
     - Grille 2 colonnes de déclencheurs (modèle Antigravity/Codex) :
       - Carte verte/accent **« Quand l'utiliser »** (`use_when_fr`)
       - Carte neutre/alerte **« Quand ne pas l'utiliser »** (`not_when_fr`)
     - Bloc **« Commande CLI d'entrée »** (`track-content-desktop --compact <entry_command>`) avec bouton **Copier la commande** en 1 clic.
     - Bloc **« Consigne agent »** (`prompt_template_fr`) + bouton **« Copier la consigne Studio »** (si une composition est ouverte, ou copie directe de la consigne sinon).
     - Bloc **« Procédure détaillée »** rendu via `<MarkdownView content={skill.markdown_guide} />`.
     - Barre d'actions : **Modifier**, **Masquer** (corbeille douce) / **Restaurer**, **Supprimer définitivement** (uniquement si déjà masqué, avec confirmation inline).
3. **`SkillsCascadeSimulator.svelte` (`< 16 Ko`) :**
   - Sélecteur d'étape sur `activePlanner.steps` (présélectionne automatiquement `activePlanner.activeStep` ou la 1ʳᵉ étape).
   - Charge `skillsHub.loadCascadeForStep(stepKey)` dès que l'étape change.
   - **Jauge de Budget Contexte Petit Agent (`MISSION_BUDGET_BYTES = 6 000 o`) :**
     - Affiche la taille UTF-8 exacte du bloc `EffectiveStepSkill` sérialisé (`effectiveBytes` o) + un bouton **« Mesurer le Colis Mission réel (`active-planner next`) »** affichant `measuredMissionBytes / 6 000 o` avec barre de progression colorée 100 % `tokens.css` (`<= 75 %` `--success`, `75–92 %` `--warning`, `> 92 %` `--error`).
   - **Vue Cascade 3 Niveaux :**
     - **Niveau 0 hérité (`globalHints`) :** cartes cliquables (`skillsHub.openGlobalSkill(hint.id)`) affichant `title`, `section`, `entryCommand` et `notWhen`.
     - **Niveau 1 + Niveau 2 fusionnés (`rules`) :** liste ordonnée avec badge de provenance (`◆ Humain`, `P Projet`, `C Chaîne`), `allowedCommands`, `parameters` (JSON formaté compact) et `autoChecks` Rust actifs.
   - État vide actionnable si aucun plan actif n'existe sur le projet (lien direct vers `Planificateur actif`).
4. **`resources/ui-v2/src/styles/skills-hub.css` (`< 14 Ko`) :**
   - Layout split-view propre et dense (maître 320 px / détail fluide), responsive, 100 % variables `tokens.css` (Clair & Sombre, 0 couleur hex/rgba codée en dur).

### SK2.6 — Passerelles Cliquables `G · <slug>` dans le Planificateur
1. **`native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` :**
   - Importer `skillsHub`.
   - Remplacer `<span class="pnf-pill">Global · {globalSlug}</span>` par un `<button type="button" class="pnf-pill pnf-pill-link" title="Ouvrir la fiche du Skill Global dans le Hub Skills" onclick={() => void skillsHub.openGlobalSkill(globalSlug)}>Global · {globalSlug}</button>`.
   - Ajouter un bouton compact **« Ouvrir le Hub Skills »** dans l'en-tête de l'îlot *Niche Skill Pack*.
2. **`native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` :**
   - Importer `skillsHub`.
   - Rendre cliquables les badges `G · {gSlug}` (mode Noyau) et `G · {hint.title}` (mode Étape) via `<button type="button" class="pc-prov-badge g pc-prov-link" onclick={() => void skillsHub.openGlobalSkill(...)}>`.
   - Sous les `globalHints` d'une étape, afficher en tooltip enrichi `hint.entryCommand` et `hint.notWhen` s'ils sont présents.
3. Ajouter le style minimal `.pnf-pill-link` (dans `planner-niche-forge.css`) et `.pc-prov-link` (dans `PlannerNodeInspector.svelte`) en 100 % `tokens.css` (cursor pointer, hover `var(--accent-stroke)`).

---

## PASSE DE VÉRIFICATION & EXÉCUTION UNIQUE (UNE SEULE FOIS après SK1 + SK2)

*(Ne lancer cette section qu'une fois les Vagues 1 et 2 de SK2 intégralement codées, afin de vérifier SK1 + SK2 ensemble en un seul passage.)*

1. **Contrôle rapide combiné UI + Rust (pour corriger en lot toute erreur éventuelle avant le Gate) :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests
   ```
2. **Contrôle des garde-fous de périmètre, tailles et hygiène :**
   - `git diff --name-only` → confirmer **0** des 11 fichiers protégés modifié.
   - Vérifier les tailles exactes en octets (`0` fichier UI v2 `> 46 080`, `0` fichier Rust `> 204 800`, tous les nouveaux fichiers sous leurs budgets SK1/SK2).
   - Vérifier `0` occurrence de `#[allow(dead_code)]` ajoutée, `0` `{@html}` dans `MarkdownView.svelte`, `0` mojibake (`ð`) et `0` couleur hex/rgba codée en dur dans les fichiers SK2.
3. **UNE SEULE Porte Qualité Complète 6/6 (sans `-SkipTests`, couvre Clippy `-D warnings` + 100 % des tests Rust SK1/SK2 + `pnpm check` + `pnpm build`) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   *Objectif strict : **`PASS (FAIL: 0, WARN: 0)`**.*
4. **UN build debug final + 3 smoke tests CLI réels (SK1 + SK2) :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   .\native\track-content-desktop\target\debug\track-content-desktop.exe --compact editing-studio skills list
   .\native\track-content-desktop\target\debug\track-content-desktop.exe --compact editing-studio skills show workflow_delivery thumbnail_studio_subject_cutout
   .\native\track-content-desktop\target\debug\track-content-desktop.exe --compact editing-studio skills sync-agent-standard --dry-run
   ```
   *(Garder `--dry-run` sur le dépôt de travail afin que `git status` ne soit pas pollué par `.agents/skills/tc-*` avant audit.)*
5. **Rédiger le rapport combiné complet** dans `native/track-content-desktop/docs/skills-evolution/LOT-SK12-REPORT.md` :
   - **Partie SK1 :** tableau des 5 sections et compteurs exacts (**34 skills**), tailles de `workflow_delivery_skills.rs` et `skills_export.rs`, résultats des tests `agent_registry` (5 sections + 100 % `entry_command`), `skills_export` (4/4), `skill_catalog`, `active_planner`, `channel_plan`.
   - **Partie SK2 :** inventaire et tailles exactes des 6 nouveaux fichiers UI v2 + fichiers modifiés, confirmation 0 mojibake / 0 hex / 0 `{@html}` / 0 fichier protégé touché, parité écran `skills_hub`.
   - **Verdict unifié :** résultat complet `Invoke-MaintenanceGate.ps1` (6/6 PASS, 0 FAIL, 0 WARN) et sorties des 3 smoke tests CLI.
