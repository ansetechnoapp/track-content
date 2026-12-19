# LOT-SK12-AUDIT — Audit Architecte Cloud & 6 Correctifs Chirurgicaux Obligatoires (Lots SK1 & SK2)

Date : 2026-12-18  
Périmètre audité : **20 fichiers + 24 requêtes de contrôle direct** (`LOT-SK12-REPORT.md`, `maintenance-gate-report.md`, cœur Rust SK1 `workflow_delivery_skills.rs`, `skills_export.rs`, `skill_catalog.rs`, `skills_edit.rs`, `agent_cli/editing_studio/skills.rs`, `skill_resolver.rs`, `catalog_scripts.rs`, `catalog_cli_studio.rs`, `agent_registry/tests.rs`, `project_root.rs`, schéma JSON v1, et toute la couche UI v2 SK2 `skillsHub.svelte.ts`, `MarkdownView.svelte`, `SkillsHubScreen.svelte`, `SkillsHubDetailPanel.svelte`, `SkillsCascadeSimulator.svelte`, `skills-hub.css`, `TabSkills.svelte`, `StudioSkillModals.svelte`, `Sidebar.svelte`, `Icon.svelte`, `App.svelte`, `CommandPaletteModal.svelte`, `PlannerNicheForgeView.svelte`, `PlannerNodeInspector.svelte`).  
Verdict : **NON VALIDÉ EN L'ÉTAT — 6 correctifs chirurgicaux obligatoires (1 bloquant Gate 5, 1 critique doublon/icônes, 3 hauts fonctionnels/tokens, 1 moyen SSOT) à appliquer en UNE SEULE vague Code-Only suivie d'UNE SEULE passe finale de validation.**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)

- **11 fichiers protégés strictement intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Cœur SK1 solide :** 5 sections, 34 skills vérifiés en CI (`not_when_fr`, `entry_command`, `.md >= 800 o`, `audio_expressive_tags` conservé dans `text_motion`), `skills_export.rs` validé (4/4 tests isolés, `discover_canonical_project_root()?.parent()` résout bien `<repo_root>/.agents/skills`), propagation `GlobalSkillHintDigest` sous `<= 6 000 o`.
- **Sécurité & budgets respectés :** 0 `{@html}` dans `MarkdownView.svelte`, 0 `#[allow(dead_code)]`, 0 `Command::new`, 0 couleur hex/rgba codée en dur dans `TabSkills.svelte` et `skills-hub.css`, 0 warning Clippy, 0 erreur `svelte-check`, 0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko.

---

## VAGUE UNIQUE (Code-Only — 0 `cargo` / 0 `pnpm` pendant l'écriture)

### Correctif 1 (BLOQUANT — Porte 5 `cargo test` à `0 failed`) — `src/agent_registry/tests.rs`
**Problème constaté :** `Invoke-MaintenanceGate.ps1` échoue en Porte 5 (`FAIL: 1, WARN: 0`) sur `agent_registry::tests::action_history_persists_and_prunes_cleanly` (`left: 2, right: 1`) car le test réutilise `tc_c1_hist_{pid}` et ne supprime que `test_history.db` (laissant les éventuels sidecars SQLite `-wal`/`-shm` ou un reliquat de dossier).

**Correction exacte dans `native/track-content-desktop/src/agent_registry/tests.rs` :**
- Dans `action_history_persists_and_prunes_cleanly()`, isoler totalement le dossier temporaire avec un suffixe unique (`pid` + `nanos`) et purger le dossier avant création :
  ```rust
  let nanos = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .map(|d| d.as_nanos())
      .unwrap_or_default();
  let dir = std::env::temp_dir().join(format!("tc_c1_hist_{}_{}", std::process::id(), nanos));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).expect("create temp hist dir");
  let db_path = dir.join("test_history.db");
  ```
- Conserver `let _ = std::fs::remove_dir_all(&dir);` en fin de test.

---

### Correctif 2 (CRITIQUE — Doublon mort `Sidebar`, 2 icônes inexistantes, `Escape` `pendingEditSection` & `Ctrl+K`)
1. **`native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` :**
   - Supprimer la ligne `{ id: 'skills_hub', label: 'Hub Skills', icon: 'book' },` du tableau **`COPILOT_TOOLS`** (ligne ~119) : cet onglet n'existe pas dans `WorkPanel` et crée un bouton mort. Conserver uniquement l'entrée dans `AGENT_SCREENS` (ligne ~111).
2. **`native/track-content-desktop/resources/ui-v2/src/components/skills/SkillsCascadeSimulator.svelte` :**
   - Remplacer `<Icon name="activity" size={12} />` (icône absente de `Icon.svelte`, rend un SVG vide) par **`<Icon name="gauge" size={12} />`**.
3. **`native/track-content-desktop/resources/ui-v2/src/components/skills/SkillsHubScreen.svelte` :**
   - Remplacer `<Icon name="info" size={12} />` (icône absente de `Icon.svelte`, rend un SVG vide) par **`<Icon name="context" size={12} />`**.
4. **`native/track-content-desktop/resources/ui-v2/src/App.svelte` :**
   - Importer `skillsHub` depuis `./lib/skillsHub.svelte` et, dans la branche `Escape` qui ferme `studio.skillEditModal` (ligne ~187), réinitialiser également `skillsHub.pendingEditSection = null;` pour éviter toute fuite de section sur une ouverture ultérieure.
5. **`native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` :**
   - Dans la génération de `keywords` (lignes ~127–132), ajouter la branche dédiée :
     ```ts
     : screenId === 'skills_hub'
       ? `ecran screen ${screenId} ${meta.label} skills hub agentskills skill.md cascade budget regles`
     ```

---

### Correctif 3 (HAUT — Tokens CSS fantômes `--radius-xs` & `--radius-md`)
**Problème constaté :** `tokens.css` définit uniquement `--radius-sm`, `--radius-capsule`, `--radius-panel`, `--radius-card` et `--radius-pill`. `MarkdownView.svelte` et `skills-hub.css` référencent `--radius-xs` (5 fois) et `--radius-md` (1 fois), qui n'existent pas.

**Correction exacte :**
1. **`native/track-content-desktop/resources/ui-v2/src/components/common/MarkdownView.svelte` :** remplacer `var(--radius-xs)` par `var(--radius-sm)` (2 occurrences).
2. **`native/track-content-desktop/resources/ui-v2/src/styles/skills-hub.css` :** remplacer `var(--radius-xs)` par `var(--radius-sm)` (3 occurrences) et `var(--radius-md)` par `var(--radius-panel)` (1 occurrence).
3. Vérifier `0` occurrence de `--radius-xs` et `--radius-md` dans ces fichiers.

---

### Correctif 4 (HAUT — Complétude fonctionnelle & synchro cache du Hub Skills / Cascade)
1. **`native/track-content-desktop/resources/ui-v2/src/components/skills/SkillsCascadeSimulator.svelte` :**
   - **Indexation étape :** remplacer `{step.orderIndex + 1}. {step.title}` par `{step.orderIndex}. {step.title}` (`orderIndex` est déjà en base 1 côté Rust).
   - **Changement de projet/plan :** suivre `activePlanner.plan?.planId` dans le `$effect` afin de recharger la cascade (ou réinitialiser `skillsHub.cascadeStepKey` si l'étape n'existe plus dans le nouveau plan) dès que l'utilisateur change de projet.
   - **Section `autoChecks` manquante :** ajouter une section **« Vérifications Rust actives (`effective.autoChecks.length`) »** affichant pour chaque check `label || kind`, `operator` et `JSON.stringify(value)` (état vide propre si aucun check).
2. **`native/track-content-desktop/resources/ui-v2/src/components/skills/SkillsHubScreen.svelte` :**
   - **Onglet Chaîne / Niche (Niveau 1) :** afficher aussi `P{nSkill.priority}`, un aperçu des règles (`nSkill.rules.slice(0, 4)` + `+N` si plus) et le compteur `{nSkill.autoChecks.length} auto-checks`.
   - **Onglet Projet Vidéo (Niveau 2) :**
     - Afficher la portée complète (`pSkill.scopeKind === 'project' ? 'projet' : `${pSkill.scopeKind}:${pSkill.scopeValue}``) et le libellé d'origine (`pSkill.origin === 'human_decision' ? '◆ Humain' : pSkill.origin === 'topic_seed' ? 'Brief sujet' : 'Agent'`).
     - Afficher un extrait des règles (`[...pSkill.rulesAdd, ...pSkill.rulesReplace].slice(0, 3)`).
     - Si `pSkill.promotedToNicheSkillId` est renseigné, afficher `<span class="sh-badge ok">Promu ✓</span>` ; sinon afficher le bouton **Promouvoir vers la Chaîne** appelant `activePlanner.promoteProjectSkillToNiche(pSkill.projectSkillId, pSkill.scopeKind === 'project' ? (activePlanner.activeStep?.phase || 'assembly') : undefined)`.
3. **`native/track-content-desktop/resources/ui-v2/src/components/skills/SkillsHubDetailPanel.svelte` :**
   - Remplacer `studio.compositions.length > 0` par `Boolean(studio.activeComp)` (condition exacte attendue par `copySkillPromptAction`).
4. **`native/track-content-desktop/resources/ui-v2/src/lib/skillsHub.svelte.ts` :**
   - Ajouter une méthode privée `private syncStudioCache(section: SkillSectionId, payload: VideoMontageSkillsPayload)` qui met à jour `studio.data.videoMontageSkills` quand `section === 'video_montage'` et `studio.skillSections = { ...studio.skillSections, [section]: payload }` pour les 4 autres sections (`text_motion`, `audio`, `visual_research`, `workflow_delivery`).
   - Appeler `this.syncStudioCache(...)` dans `reloadSection`, `saveModalSkill`, `softDelete`, `restoreAll` et `hardDelete` pour garantir une cohérence immédiate entre le Hub Skills et `TabSkills`.

---

### Correctif 5 (HAUT — Finitions `TabSkills.svelte`, `StudioSkillModals.svelte` & `PlannerNicheForgeView.svelte`)
1. **`native/track-content-desktop/resources/ui-v2/src/components/studio/TabSkills.svelte` :**
   - Ajouter dans `.sk-header-top` (juste après `+ Ajouter`) le bouton passerelle `<button type="button" class="sk-link-btn" onclick={() => app.openScreen('skills_hub')} title="Ouvrir le Hub Skills unifié">Hub Skills →</button>`.
   - Ajouter la branche `section === 'workflow_delivery' ? 'SKILLS GOUVERNANCE & LIVRAISON'` dans `.sk-eyebrow`.
   - Supprimer `white-space: pre-wrap;` dans `.sk-guide-md` (qui déforme les blocs `<MarkdownView>`).
   - Dans le bandeau `openGuideSkill.entry_command`, ajouter un bouton discret `<Icon name="copy" size={11} />` copiant `track-content-desktop --compact ${openGuideSkill.entry_command}` avec retour visuel (`noticeText`).
   - Supprimer la fonction morte `defaultCategoryForSection` et remplacer les 2 derniers glyphes bruts `ℹ` / `✎` du menu kebab par `<Icon name="context" size={12} />` et `<Icon name="edit" size={12} />`.
2. **`native/track-content-desktop/resources/ui-v2/src/components/studio/StudioSkillModals.svelte` :**
   - Calculer un `$derived` `missingRequiredFields` vérifiant les 6 champs requis par `validate_skill_input()` (`name_fr`, `category_fr`, `summary_fr`, `intent_fr`, `use_when_fr`, `prompt_template_fr`).
   - Afficher une note discrète si `missingRequiredFields.length > 0` et désactiver le bouton `Enregistrer` tant qu'un champ obligatoire est vide.
3. **`native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` :**
   - Dans l'en-tête de l'îlot *Niche Skill Pack et Gabarit de Plan*, ajouter un bouton compact `<button type="button" class="pnf-btn" onclick={() => app.openScreen('skills_hub')}><Icon name="book" size={12} /> Hub Skills</button>`.

---

### Correctif 6 (MOYEN — Parité SSOT `catalog_cli_studio.rs`)
Dans `native/track-content-desktop/src/agent_registry/catalog_cli_studio.rs` :
- Passer `supports_dry_run` de `false` à **`true`** sur `cli.editing_studio.skills.sync_agent_standard`.
- Renseigner `ui_rpc_equivalents` sur les entrées `cli.editing_studio.skills.*` (via `with_rpc` ou un helper dédié de 6 lignes dans `catalog_cli_studio.rs`) :
  - `cli.editing_studio.skills.list` → `["studio.skills.list"]`
  - `cli.editing_studio.skills.render_prompt` → `["studio.skills.copy_prompt"]`
  - `cli.editing_studio.skills.edit` → `["studio.skills.create", "studio.skills.update"]`
  - `cli.editing_studio.skills.sync_agent_standard` → `["studio.skills.sync_agent_standard"]`

---

## PASSE DE REVALIDATION UNIQUE (UNE SEULE FOIS après les 6 correctifs Code-Only)

1. **Contrôle rapide UI + Rust :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests
   ```
2. **Contrôle statique des garde-fous :**
   - Confirmer `0` fichier protégé modifié, `0` occurrence de `--radius-xs` / `--radius-md` dans `MarkdownView.svelte` et `skills-hub.css`, `0` occurrence de `name="activity"` ou `name="info"` dans `components/skills/`, `1` seule occurrence de `'skills_hub'` dans `Sidebar.svelte`, et `0` fichier UI v2 `> 46 080` o.
3. **UNE SEULE Porte Qualité Complète 6/6 (sans `-SkipTests`) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   *Objectif strict et obligatoire : **`PASS (FAIL: 0, WARN: 0)`** — 100 % des tests Rust PASS, 0 failed.*
4. **UN build debug final + smoke test CLI `sync-agent-standard --dry-run` :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   .\native\track-content-desktop\target\debug\track-content-desktop.exe --compact editing-studio skills sync-agent-standard --dry-run
   ```
5. **Compléter `native/track-content-desktop/docs/skills-evolution/LOT-SK12-REPORT.md`** en ajoutant la section **`## 4. Revalidation post-audit SK1/SK2`** avec le tableau des 6 correctifs, les tailles mises à jour et le verdict **`Invoke-MaintenanceGate.ps1` = 6/6 PASS (`FAIL: 0, WARN: 0`)**.
