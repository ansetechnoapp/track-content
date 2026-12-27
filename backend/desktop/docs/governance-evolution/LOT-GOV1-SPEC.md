# LOT-GOV1-SPEC — Page Dédiée « Gouvernance & Décisions » (Boîte Split-View, Règles & Cadence, Historique Complet)

Date : 2026-12-18  
Plan directeur : [MASTER-PLAN.md](MASTER-PLAN.md)  
Mode d'exécution : **1 Vague Code-Only (0 `cargo` / 0 `pnpm` intermédiaire) → 1 Passe de Vérification Unique**

---

## 0. Garde-Fous Non Négociables

1. **Zéro modification sur les 11 fichiers protégés :**
   `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
   *(Note importante : `state.svelte.ts` n'a PAS besoin d'être modifié car `openScreen()` s'appuie dynamiquement sur `isScreenId()` exporté par `catalog.ts` !)*
2. **Budgets de modularité stricts :**
   - 0 fichier `.rs` > `204 800` o (200 Ko)
   - 0 fichier UI v2 (`.svelte`, `.ts`, `.css`) > `46 080` o (45 Ko)
   - Plafonds cibles GOV1 :
     - `resources/ui-v2/src/lib/autopilot.svelte.ts` : `< 16 000` o
     - `resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` : `< 6 000` o *(allégé depuis 19 156 o !)*
     - `resources/ui-v2/src/components/governance/GovernanceScreen.svelte` *(nouveau)* : `< 14 000` o
     - `resources/ui-v2/src/components/governance/GovernanceDecisionInbox.svelte` *(nouveau)* : `< 22 000` o
     - `resources/ui-v2/src/components/governance/GovernanceRulesPanel.svelte` *(nouveau)* : `< 16 000` o
     - `resources/ui-v2/src/components/governance/GovernanceHistoryPanel.svelte` *(nouveau)* : `< 12 000` o
     - `resources/ui-v2/src/styles/governance.css` *(nouveau)* : `< 14 000` o
3. **Design System 100 % `tokens.css` Clair & Sombre :**
   - Zéro couleur hex (`#...`) ou `rgba(...)` codée en dur dans les composants `.svelte` ou dans `governance.css`. Utiliser exclusivement `var(--bg-*)`, `var(--text-*)`, `var(--border*)`, `var(--separator)`, `var(--accent*)`, `var(--success*)`, `var(--warning*)`, `var(--error*)` et `color-mix(in srgb, ...)`.
4. **Accessibilité & Propreté Svelte 5 :**
   - `svelte-check` à **`0 errors and 0 warnings`**.
   - Zéro `<form>` requis (boutons `type="button"` explicites).
   - Respect strict du verrou compte (`workspaceHub.locked`) : désactiver toute mutation quand verrouillé.

---

## VAGUE UNIQUE (Code-Only) — Implémentation Complète GOV1

*Rappel : ne lancer aucune commande `pnpm` ni `cargo` pendant l'écriture des fichiers ci-dessous.*

### GOV1.1 — Enregistrement de l'écran canonique `governance` (Rust + Shell UI v2)
1. **`native/track-content-desktop/src/ui_v2/agent_live.rs` :**
   - Dans `map_destination_to_screen`: ajouter `"governance" | "decisions" => Some("governance"),`.
   - Dans `map_screen_to_destination`: ajouter `"governance" => "governance",`.
2. **`native/track-content-desktop/src/ui_v2/mod.rs` :**
   - Dans le test `browser_viewport_mode_is_strictly_scoped_across_all_screens`, ajouter `("governance", false, true),` dans la table de vérification.
3. **`native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` :**
   - Ajouter `"'governance'",` dans `required_screens`.
   - Ajouter les 5 nouveaux chemins dans `expected_paths` :
     - `"resources/ui-v2/src/components/governance/GovernanceScreen.svelte"`
     - `"resources/ui-v2/src/components/governance/GovernanceDecisionInbox.svelte"`
     - `"resources/ui-v2/src/components/governance/GovernanceRulesPanel.svelte"`
     - `"resources/ui-v2/src/components/governance/GovernanceHistoryPanel.svelte"`
     - `"resources/ui-v2/src/styles/governance.css"`
   - Conserver `"resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte"` (qui reste monté en version compacte dans `WorkPanel.svelte`).
4. **`native/track-content-desktop/resources/ui-v2/src/lib/types.ts` :**
   - Ajouter `| 'governance'` à `export type ScreenId`.
5. **`native/track-content-desktop/resources/ui-v2/src/lib/catalog.ts` :**
   - Dans `SCREEN_META`: ajouter `governance: { label: 'Gouvernance & Décisions', icon: 'shield' }` *(vérifier si `'shield'` existe dans `Icon.svelte` ; sinon utiliser `'check'` ou `'bell'` ou `'sparkles'` existant — vérifier avant écriture !)*.
   - Dans `SCREEN_ORDER` et `MAIN_WORKSPACE_SCREENS`: insérer `'governance'` juste après `'planner_canvas'`.
6. **`native/track-content-desktop/resources/ui-v2/src/lib/activityBar.ts` :**
   - Dans `drawerForScreen(screen)`: ajouter `case 'governance':` dans le groupe retournant `'agents'`.
7. **`native/track-content-desktop/resources/ui-v2/src/components/App.svelte` :**
   - Déclarer `const loadGovernanceScreen = () => import('./components/governance/GovernanceScreen.svelte');`.
   - Dans `<main class="central-stage">`, ajouter :
     ```svelte
     {:else if app.screen === 'governance'}
       <AsyncView loader={loadGovernanceScreen} />
     ```
8. **`native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` :**
   - Dans `AGENT_SCREENS`, ajouter `{ id: 'governance', label: 'Gouvernance & Décisions', icon: '<icône valide>' }` juste après `planner_canvas`.
   - Afficher sur cette ligne la pastille ambre `{autopilot.pendingCount}` quand `entry.id === 'governance' && autopilot.pendingCount > 0` (importer `autopilot` depuis `../lib/autopilot.svelte`).
9. **`native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` :**
   - Ajouter `'governance'` dans `SCREEN_ORDER` (juste après `'planner_canvas'`), et enrichir `keywords` pour `governance` avec `'gouvernance decisions arbitrer autopilote directives cadence'`.
10. **`native/track-content-desktop/resources/ui-v2/src/components/Titlebar.svelte` & `shell.css` :**
    - Dans `.tb-studio-group` (juste avant le bouton `Copilote`), si `autopilot.pendingCount > 0`, afficher une pilule ambre discrète cliquable `.tb-governance-pill` :
      - Contenu : `◆ {autopilot.pendingCount > 9 ? '9+' : autopilot.pendingCount}`
      - Tooltip : `{ label: 'Gouvernance & Décisions', detail: '${autopilot.pendingCount} décision(s) en attente · ouvrir la page dédiée' }`
      - Action : `onclick={() => app.openScreen('governance')}` (ouvre directement la page dédiée sans ouvrir le WorkPanel qui compresse le Studio !).
    - Dans `shell.css`, styler `.tb-governance-pill` 100 % `tokens.css` (`background: var(--warning-soft); color: var(--warning); border: 1px solid color-mix(in srgb, var(--warning) 45%, transparent); height: 24px; padding: 0 8px; border-radius: var(--radius-pill); font-size: 11px; font-weight: 700;`).
11. **Bonus micro-fix sur `resources/ui-v2/src/styles/studio-layout.css` :**
    - Ajouter `.studio-compact-bar .btn { white-space: nowrap; flex-shrink: 0; }` et `.studio-compact-bar { scrollbar-width: none; }` pour que `Modèles & Worlds` ne se plie plus jamais sur 3 lignes en mode compact.

---

### GOV1.2 — Extension du Store `resources/ui-v2/src/lib/autopilot.svelte.ts` (`< 16 Ko`)
Conserver 100 % des propriétés et méthodes existantes (`summary`, `activeRun`, `pendingDecisions`, `resolvedDecisions`, `pendingCount`, `loadForProject`, `startRun`, `setRunStatus`, `resolveDecision`, `dismissDecision`, `applyPush`, `openDecisionContext`), et ajouter proprement :
1. **États réactifs additionnels :**
   - `scopeMode = $state<'project' | 'channel'>('project');`
   - `runs = $state<AutopilotRunRecord[]>([]);` (tous les runs de la chaîne active, triés par `updatedAtMs DESC`)
   - `dismissedDecisions = $state<HumanDecisionCard[]>([]);` (décisions ignorées)
   - `channelPendingDecisions = $state<HumanDecisionCard[]>([]);` (décisions en attente sur toute la chaîne active)
   - `channelResolvedDecisions = $state<HumanDecisionCard[]>([]);` (historique complet de la chaîne active, sans troncature à 5 — garder jusqu'à 100 entrées)
   - `channelDismissedDecisions = $state<HumanDecisionCard[]>([]);`
2. **Méthode `loadForProject(projectId?, options?)` enrichie (100 % rétrocompatible) :**
   - Appeler `autopilot.decisions.list` avec `{ channelId, status: 'pending' }`, `{ channelId, status: 'resolved' }` et `{ channelId, status: 'dismissed' }` (ou si `selectedProjectId` est vide, tout charger au niveau chaîne).
   - Peupler à la fois les listes **chaîne entière** (`channelPendingDecisions`, `channelResolvedDecisions`, `channelDismissedDecisions`) et les listes **filtrées projet actif** (`pendingDecisions`, `resolvedDecisions` sans `.slice(0, 5)` mais triées par `(b.resolvedAtMs ?? b.updatedAtMs) - (a.resolvedAtMs ?? a.updatedAtMs)`, `dismissedDecisions`).
   - Peupler `this.runs = listFrom(runs, 'runs').sort((a, b) => b.updatedAtMs - a.updatedAtMs);`.
   - Ajouter les getters :
     - `get scopedPendingDecisions(): HumanDecisionCard[]` (retourne `channelPendingDecisions` si `scopeMode === 'channel'`, sinon `pendingDecisions`).
     - `get scopedHistoryDecisions(): HumanDecisionCard[]` (fusionne `resolved` + `dismissed` selon `scopeMode`, triée par `(b.resolvedAtMs ?? b.updatedAtMs) - (a.resolvedAtMs ?? a.updatedAtMs)`).
     - `get channelPendingCount(): number` (`this.channelPendingDecisions.length`).
3. **Saut contextuel cross-projet dans `openDecisionContext(card)` :**
   - Si `card.projectId` est non vide et différent de `app.activeProject.projectId`, appeler `void app.activateProject(card.projectId)` avant d'ouvrir la vue Studio / l'écran cible, afin qu'une décision ouverte depuis la vue **`Toute la chaîne`** bascule automatiquement sur le bon projet !

---

### GOV1.3 — Allègement de `WorkPanelDecisionQueue.svelte` (`< 6 Ko`)
Remplacer le gros panneau de 19 Ko monté dans `WorkPanel → Accueil` par une **capsule de statut compacte et discrète** (1 seul bloc épuré, hauteur ~72 px max) :
- **Ligne 1 :**
  - Eyebrow `GOUVERNANCE · DÉCISIONS ◆` + pastille statut (`Autopilote actif` / `En attente de votre avis` / `En pause` / `Autopilote prêt`) + phase courante (`Audit`, `Montage`…).
  - Pastille compteur : ambre **`{autopilot.pendingCount} à trancher`** si `> 0`, ou neutre **`0 en attente`** (avec mention discrète `+ X sur la chaîne` si `channelPendingCount > pendingCount`).
- **Ligne 2 (actions 1-clic) :**
  - Bouton primaire **`Ouvrir Gouvernance →`** (`onclick={() => app.openScreen('governance')}`).
  - Bouton secondaire compact **`Pause` / `Reprendre` / `Lancer`** (`toggleRun()`).
  - Bouton secondaire discret **`Plan Projet`** (`activePlanner.setWorkspaceMode('plan'); app.openScreen('planner_canvas');`).
- **Aucun formulaire, aucune grille 7 phases, aucune liste de décisions, aucun `<details>` historique dans le WorkPanel.**

---

### GOV1.4 — Nouvelle Page Dédiée `components/governance/` + `styles/governance.css`

Créer le dossier `native/track-content-desktop/resources/ui-v2/src/components/governance/` et `native/track-content-desktop/resources/ui-v2/src/styles/governance.css` :

#### 1. `GovernanceScreen.svelte` (`< 14 Ko`) — En-tête de Pilotage + 3 Onglets
- **Chargement réactif (`$effect`) :** recharge `autopilot.loadForProject(app.activeProject.projectId || undefined)`, `activePlanner.loadForContext(...)`, `workspaceLeases.refresh()` dès que le projet ou la chaîne change.
- **En-tête exécutif calme (`.gov-header`) :**
  - Gauche : eyebrow `GOUVERNANCE · SUPERVISION AGENT`, titre `Gouvernance & Décisions`, sous-titre indiquant la chaîne active (`workspaceHub.activeChannel?.name`) et le projet actif (`app.activeProject.title`).
  - Droite :
    - Sélecteur de portée segmenté : **`Projet actif`** (`scopeMode = 'project'`) | **`Toute la chaîne`** (`scopeMode = 'channel'`, badge `channelPendingCount` si `> 0`).
    - Bouton contrôle Autopilote (`Pause` / `Reprendre` / `Lancer l'autopilote`, désactivé si verrouillé ou aucun projet actif).
    - Bouton **`Plan Projet`** (`planner_canvas`) + bouton **`Actualiser`**.
- **Rail de progression 7 phases sur 1 seule ligne horizontale aérée (`.gov-stage-rail`) :**
  - Affiché en mode `Projet actif` (quand un projet est actif) : `1 Idéation → 2 Script → 3 Audio → 4 Visuels → 5 Montage → 6 Audit → 7 Livraison`, dérivé en priorité du `activePlanner` (même logique `effectiveStageId` éprouvée), avec connecteurs visuels propres.
- **Barre de 3 onglets (`.gov-tabs`) :**
  1. **`À trancher`** (badge ambre `{autopilot.scopedPendingDecisions.length}` si `> 0`) → `<GovernanceDecisionInbox />`
  2. **`Règles & Cadence`** (badge `{activeAgentLeasesCount} actif(s)` si `> 0`) → `<GovernanceRulesPanel />`
  3. **`Historique`** (badge `{autopilot.scopedHistoryDecisions.length}`) → `<GovernanceHistoryPanel />`
- Bandeaux discrets `autopilot.error` / `autopilot.notice`.

#### 2. `GovernanceDecisionInbox.svelte` (`< 22 Ko`) — Split-View Maître / Détail (`38 % / 62 %`)
- **Si `autopilot.scopedPendingDecisions.length === 0` → État « Inbox Zero » utile et apaisant (`.gov-inbox-zero`) :**
  - Carte centrale sobre : icône de validation verte, titre **`Aucune décision humaine en attente`**, sous-titre *« Les agents disposent de toutes les validations nécessaires pour avancer en autonomie. »*.
  - **2 cartes de contexte utiles juste en dessous (grille 2 colonnes) :**
    1. **Prochaine porte humaine prévue :** lit `activePlanner.steps` pour trouver la prochaine étape `pending | active | waiting_human` ayant `requiresHumanGate === true` (affiche son numéro, titre, phase + bouton **`Voir dans le Plan Projet`**).
    2. **Activité & baux agents en cours :** lit `workspaceLeases.leases` (baux non-`human_ui`) et affiche les zones actives en direct (ou *« Aucun agent n'occupe de zone actuellement »*) + lien **`Ouvrir Règles & Cadence`**.
- **Si `>= 1` décision en attente → Split-View 2 colonnes (`.gov-split`) :**
  - **Colonne gauche — File triée (`.gov-list-col`) :**
    - Filtres rapides : `Toutes`, `Bloquantes ◆`, `Choix`, `Revue`, `Apports`, `Déblocages`.
    - Tri automatique : `blocking === true` en premier, puis `createdAtMs ASC` (les plus anciennes en haut).
    - Chaque ligne (`.gov-queue-item`, `class:selected`) affiche : badge type + badge `Bloquant` (ambre si bloquant), titre de la décision, nom du projet (résolu via `app.activeProjects` quand `scopeMode === 'channel'`), phase et demandeur (`requestedByAgent`).
    - Sélection automatique de la 1re carte visible si `selectedDecisionId` n'est plus dans la liste.
  - **Colonne droite — Salle d'arbitrage grand format (`.gov-detail-col`) :**
    - En-tête : badges (`Choix / Revue / Apport / Déblocage`, `Bloquant`, `Phase`, `Projet`), titre `h2`, auteur (`Demandé par {agent}`) + horodatage lisible.
    - **Bloc Prompt complet :** affichage lisible et spacieux de `card.prompt` (avec `white-space: pre-wrap; line-height: 1.55;`).
    - **Bouton saut contextuel (quand `targetStudioView`, `targetScreen`, `targetTimecodeSec !== null` ou `kind === 'review_segment'`) :**
      - **`Ouvrir dans le Studio @ MM:SS`** (ou `Ouvrir la vue cible`) → `autopilot.openDecisionContext(card)`.
    - **Zone d'arbitrage typée selon `card.kind` :**
      - `choice` : grille de cartes d'options (`.gov-option-card`) avec badge raccourci `1`, `2`, `3`, titre gras et description `summary`, + zone `Note facultative`.
      - `review_segment` : zone `Votre retour / consignes de retouche` (rows=4), deux boutons clairs **`Valider ce passage`** (primaire) et **`Demander une retouche`** (secondaire/ambre).
      - `provide_asset` : bouton **`Choisir un fichier…`** (`work_panel.pick_media_file`) + champ chemin/note modifiable + affichage du `expectedAssetKind`.
      - `unlock_gate` : bandeau récapitulatif de la porte à débloquer + bouton primaire **`Approuver & Débloquer`**.
    - **Bloc Boucle d'apprentissage (sur `choice` et `review_segment`) :**
      - Case 1 : **`Mémoriser comme directive pour cette chaîne`** (`rememberDirective`) — explication 1 ligne.
      - Case 2 : **`Enregistrer en Skill Projet sur cette phase`** (`saveAsProjectSkill`, `projectSkillScope: 'phase'`) — explication 1 ligne.
    - **Pied d'action :** bouton principal de validation (`Ctrl+Entrée`) + bouton discret **`Ignorer cette demande`** (`dismissDecision`) avec garde `disabled={autopilot.busy || workspaceHub.locked}`.
  - **Raccourcis clavier (via `<svelte:window onkeydown={...} />`, uniquement hors `<input>`/`<textarea>`/`<select>`) :**
    - `ArrowDown` / `ArrowUp` : naviguer dans la file filtrée.
    - `1`..`9` : sélectionner l'option correspondante sur une carte `choice`.
    - `Ctrl+Enter` / `Cmd+Enter` (y compris dans `<textarea>`) : valider la décision sélectionnée si prête.

#### 3. `GovernanceRulesPanel.svelte` (`< 16 Ko`) — Règles, Cadence, Directives & Baux
Organisation en grille 2 colonnes propres (`.gov-rules-grid`, responsive 1 colonne `< 960px`) :
1. **Carte 1 — Cadence de revue humaine :**
   - Monte directement `<PlannerReviewPolicyBar scope="channel" channelId={workspaceHub.activeChannel?.channelId ?? ''} />` (et un second bloc compact `scope="project"` si un projet actif est sélectionné, avec légende claire *« Surcharge pour le projet actif »*).
2. **Carte 2 — Mode d'autonomie & Verrou compte :**
   - Affiche le compte actif (`displayName`, `@handle`) et un sélecteur segmenté 3 modes sur `collabPreferences.autonomyMode` :
     - **`Autopilote`** (`autopilot`) — avance librement entre les portes humaines.
     - **`Guidé`** (`guided`) — sollicite plus facilement votre avis sur les choix créatifs.
     - **`Tout valider`** (`review_all`) — exige une confirmation humaine à chaque jalon.
   - Changement sauvegardé immédiatement via `workspaceHub.updateAccount(account.accountId, { collabPreferences: { ...snapshot, autonomyMode } })`.
   - Bascule `autoOpenReviewTimecode` (*« Ouvrir automatiquement le timecode lors d'une revue »*) + bouton discret **`Gérer comptes, PIN & ADN…`** (`workspaceHub.openModal('account')`).
3. **Carte 3 — Directives mémorisées pour vos agents (`agentDirectives`) :**
   - Liste claire des directives actuelles (`activeAccount.collabPreferences.agentDirectives`) avec bouton `×` pour en retirer une.
   - Champ texte + bouton **`+ Ajouter une directive`** pour en ajouter une sans passer par la modale compte (sauvegarde via `workspaceHub.updateAccount(...)`, en clonant proprement avec `$state.snapshot`).
4. **Carte 4 — Baux agents & Zones verrouillées en direct (`workspaceLeases`) :**
   - Liste des baux actifs (`workspaceLeases.leases.filter(l => l.ownerKind !== 'human_ui')`) montrant agent, projet, portée (`scopeKind`), tâche en cours (`taskSummary`), et actions **`Demander pause`** (`workspaceLeases.requestCancel(lease.leaseId)`) / **`Forcer déblocage`** (`workspaceLeases.forceUnlock(lease.leaseId)`).
   - État vide propre : *« Aucune zone actuellement verrouillée par un agent. »*.

#### 4. `GovernanceHistoryPanel.svelte` (`< 12 Ko`) — Journal d'Audit Complet
- **Barre de filtres :** recherche texte (`title`, `prompt`, `responseText`, `requestedByAgent`), filtre statut (`Toutes`, `Résolues`, `Ignorées`), filtre phase (`Toutes phases` + les 7 phases).
- **Tableau / Liste chronologique complète** (triée du plus récent au plus ancien) :
  - Badge statut (`Résolue` vert / `Ignorée` neutre), badge type (`Choix`, `Revue`…), badge phase, nom du projet (si mode chaîne), date/heure formatée (`Intl.DateTimeFormat('fr-FR', { dateStyle: 'short', timeStyle: 'short' })`).
  - Titre + décision prise (`selectedOptionId` résolu en libellé d'option si trouvé dans `card.options`, sinon `responseText` ou `providedPath`).
  - Pastille **`Directive mémorisée`** si `card.rememberedDirective` est non vide (avec le texte mémorisé).
  - Bouton discret **`Voir contexte`** (`autopilot.openDecisionContext(card)`) si une vue/timecode est associée.

---

## 1. Passe de Vérification Unique (Exécutée UNE SEULE FOIS après la Vague Code-Only)

1. **Contrôle rapide compile/types (batch-fix si nécessaire) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests` → code `0`
2. **Contrôle des garde-fous :**
   - `git diff --name-only` : **0** des 11 fichiers protégés modifiés (vérifier particulièrement `state.svelte.ts` = 0 diff !).
   - `Get-Item` sur tous les fichiers créés/modifiés : **0** UI v2 `> 46 080` o, **0** Rust `> 204 800` o, `WorkPanelDecisionQueue.svelte < 6 000` o.
   - **0** couleur hex/`rgba()` codée en dur dans `components/governance/*.svelte`, `WorkPanelDecisionQueue.svelte` et `styles/governance.css`.
3. **Tests ciblés rapides (`-- --test-threads=1`) :**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop browser_viewport_mode_is_strictly_scoped_across_all_screens -- --test-threads=1`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop autopilot -- --test-threads=1`
4. **Porte Qualité Complète 6/6 (`Invoke-MaintenanceGate.ps1` sans `-SkipTests`) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   *(Si les 2 tests `worker::tests::media_command_*` sensibles à la charge 8 cœurs timeoutent, les relancer isolément en `-- --test-threads=1` et le consigner factuellement.)*
5. **Compilation finale du binaire debug :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   ```
6. **Rapport final obligatoire :**
   Écrire `native/track-content-desktop/docs/governance-evolution/LOT-GOV1-REPORT.md` avec :
   - Résumé des changements (`GOV1.1` → `GOV1.4`),
   - Tableau exact des fichiers créés/modifiés + tailles `Get-Item` en octets,
   - Preuve `0` fichier protégé modifié et `100 % tokens.css`,
   - Résultats exacts de `pnpm check`, tests ciblés, `Invoke-MaintenanceGate.ps1` et `cargo build`.
