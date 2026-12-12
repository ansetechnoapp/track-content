# LOT-N1-SPEC — Comptes Utilisateurs Locaux & Espaces Multi-Chaînes (Niches) avec ADN de Chaîne

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-11  
> **Plan parent :** `native/track-content-desktop/docs/channel-autopilot-evolution/MASTER-PLAN.md`  
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N1-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(203 436 o — proche du plafond 204 800 o : 0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(44 995 o)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` octets).
- **0 fichier UI v2 > 45 Ko** (`46 080` octets).
- `src/agent_cli.rs` < `69 000` o ; `src/ui_bridge/handlers.rs` < `24 000` o ; `resources/ui-v2/src/lib/state.svelte.ts` < `34 000` o ; `PopoverHost.svelte` < `29 000` o ; `Titlebar.svelte` < `21 000` o ; `Sidebar.svelte` < `25 000` o.
- **Zéro `#[allow(dead_code)]` ajouté.**

### Nouveaux fichiers à créer
1. `native/track-content-desktop/src/workspace_hub/mod.rs` *(modèles publics `AccountSummary`, `CollaborationPreferences`, `ChannelRecord`, `ChannelDna`, `ProjectChannelBinding`, `WorkspaceBootstrapSummary`, helpers d'accès rapides — < 16 Ko)*
2. `native/track-content-desktop/src/workspace_hub/auth.rs` *(hachage salé itératif SHA-256 à 100 000 rondes via `sha2`, génération de sel aléatoire via `uuid::Uuid::new_v4`, vérification en temps constant, validation stricte handle/email/PIN — < 10 Ko)*
3. `native/track-content-desktop/src/workspace_hub/store.rs` *(store SQLite auto-initialisé `WorkspaceHubStore`, CRUD comptes, login/logout/lock/unlock, CRUD chaînes/niches + ADN, liaisons projet <-> chaîne, migration paresseuse douce + suite de tests unitaires — < 34 Ko)*
4. `native/track-content-desktop/src/agent_cli/workspace.rs` *(commandes CLI `workspace *` avec validation JSON stricte et notification `cli_notify` — < 18 Ko)*
5. `native/track-content-desktop/src/ui_bridge/workspace_hub.rs` *(routeur JSON-RPC `workspace.*` + émission d'événements `workspace.changed` — < 18 Ko)*
6. `native/track-content-desktop/src/agent_registry/catalog_cli_workspace.rs` *(enregistrement SSOT des commandes CLI `workspace` et de leurs `ui_rpc_equivalents` — < 14 Ko)*
7. `native/track-content-desktop/schemas/workspace-account-request.v1.schema.json` *(schéma JSON Draft 2020-12 création/mise à jour compte & préférences collaboratives)*
8. `native/track-content-desktop/schemas/workspace-channel-request.v1.schema.json` *(schéma JSON Draft 2020-12 création/mise à jour chaîne/niche & `ChannelDna`)*
9. `native/track-content-desktop/resources/ui-v2/src/lib/workspaceHub.svelte.ts` *(store Svelte 5 dédié aux comptes, niches, ADN et assignations de projets — < 16 Ko)*
10. `native/track-content-desktop/resources/ui-v2/src/components/modals/WorkspaceHubModal.svelte` *(modale de gestion Comptes / Connexion / Chaînes-Niches & ADN / Affectation Projets, 100 % `tokens.css` Clair & Sombre — < 28 Ko)*

### Fichiers existants à modifier (modifications chirurgicales)
1. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod workspace_hub;`)*
2. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod workspace;`, router `["workspace", rest @ ..]` vers `workspace::dispatch(rest)` et ajouter 1 ligne dans `print_help()`)*
3. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `"workspace-account-request.v1.schema.json"` et `"workspace-channel-request.v1.schema.json"` dans `SCHEMAS`)*
4. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_workspace;` et l'inclure dans `registry()`)*
5. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod workspace_hub;`)*
6. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(router `m if m.starts_with("workspace.") => super::workspace_hub::dispatch(m, &request.params, context, &mut events)`)*
7. `native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs` *(ajouter `"workspace": crate::workspace_hub::bootstrap_summary_json()` dans `build_bootstrap_payload`)*
8. `native/track-content-desktop/src/ui_bridge/handlers/projects_handlers.rs` *(dans `handle_projects_create` lorsque `!preview_only`, lier automatiquement le nouveau `project_id` à la chaîne active via `crate::workspace_hub::assign_project_to_active_channel(project_id, "production")` en best-effort)*
9. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 10 nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter `'workspace-switcher'` à `PopoverKind` et les types `WorkspaceBootstrapSummary`, `WorkspaceAccountSummary`, `WorkspaceChannelSummary`, `ChannelDna`, `CollaborationPreferences` sur `BootstrapData`)*
11. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` *(relayer l'événement WebSocket `'workspace.changed'` vers `workspaceHub.applyPush(payload)`)*
12. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(hydrater `workspaceHub` après bootstrap et monter `WorkspaceHubModal.svelte` paresseusement via `AsyncView` lorsque `workspaceHub.modalOpen` est vrai)*
13. `native/track-content-desktop/resources/ui-v2/src/components/Titlebar.svelte` *(ajouter la capsule discrète `[Compte · Chaîne]` ouvrant le popover `'workspace-switcher'` à côté de `.project-capsule`)*
14. `native/track-content-desktop/resources/ui-v2/src/components/PopoverHost.svelte` *(ajouter la branche `{:else if pop.kind === 'workspace-switcher'}` permettant de changer de chaîne en 1 clic, de verrouiller le compte ou d'ouvrir `WorkspaceHubModal`)*
15. `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` *(dans le tiroir `projects`, ajouter un commutateur compact `Niche active | Tous` qui filtre les projets par `workspaceHub.activeChannelId` tout en affichant les projets non encore assignés dans la chaîne par défaut)*

---

## Étape 1 — Socle Rust `src/workspace_hub/` (SQLite auto-initialisé + Auth locale + Multi-Niches)

### 1.1 Schéma SQLite dans `WorkspaceHubStore::from_database(database: Database)`
Ne **pas** modifier `src/storage.rs`. Configurer `database.connection.busy_timeout(Duration::from_secs(2))` puis exécuter `execute_batch`:

```sql
CREATE TABLE IF NOT EXISTS workspace_accounts (
    account_id TEXT PRIMARY KEY,
    handle TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    email TEXT NOT NULL DEFAULT '',
    avatar_color TEXT NOT NULL DEFAULT '#4E9AF1',
    pin_salt TEXT,
    pin_hash TEXT,
    collab_preferences_json TEXT NOT NULL DEFAULT '{}',
    is_default INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    last_login_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS workspace_channels (
    channel_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    slug TEXT NOT NULL,
    name TEXT NOT NULL,
    niche_topic TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT 'fr',
    target_format TEXT NOT NULL DEFAULT '16:9',
    description TEXT NOT NULL DEFAULT '',
    accent_color TEXT NOT NULL DEFAULT '#7AC8C5',
    dna_json TEXT NOT NULL DEFAULT '{}',
    is_default INTEGER NOT NULL DEFAULT 0,
    archived INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(account_id, slug)
);

CREATE INDEX IF NOT EXISTS idx_workspace_channels_account
    ON workspace_channels(account_id, archived, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS workspace_channel_projects (
    project_id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'production',
    assigned_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_workspace_channel_projects_channel
    ON workspace_channel_projects(channel_id, role);
```

Clés persistées dans `app_settings` (via `database.setting_value` / `database.set_setting_text`) :
- `workspace.active_account_id`
- `workspace.active_channel_id`
- `workspace.session_locked` (`"true"` | `"false"`)

### 1.2 Amorçage automatique non destructif (`ensure_default_workspace`)
À l'ouverture de `WorkspaceHubStore` :
1. Si `workspace_accounts` est vide, créer automatiquement le compte par défaut :
   - `account_id = "acc_default"`, `handle = "principal"`, `display_name = "Créateur Principal"`, `is_default = 1`, sans verrou PIN (`pin_salt = NULL`, `pin_hash = NULL`).
2. Si le compte actif n'a aucune chaîne non archivée, créer automatiquement sa chaîne par défaut :
   - `channel_id = "ch_default"` (pour `acc_default`, ou `ch_<uuid>` pour un autre compte), `slug = "principale"`, `name = "Chaîne Principale"`, `niche_topic = "Général"`, `language = "fr"`, `target_format = "16:9"`, `is_default = 1`.
3. Si `workspace.active_account_id` ou `workspace.active_channel_id` est absent/invalide, pointer vers le compte/chaîne par défaut et `workspace.session_locked = "false"`.
4. **Règle de rétrocompatibilité critique :** tous les projets déjà existants dans `projects` / `project_registry` qui n'ont pas encore de ligne dans `workspace_channel_projects` sont considérés virtuellement rattachés à la chaîne `is_default = 1` du compte par défaut (zéro perte de projet, zéro blocage des tests existants).

### 1.3 Sécurité locale (`src/workspace_hub/auth.rs`)
- Utiliser uniquement `sha2::Sha256` et `uuid::Uuid::new_v4()` (déjà dans `Cargo.toml`).
- `hash_secret(secret: &str, salt: &str) -> String` :
  - Rejeter les secrets vides ou `< 4` caractères ou `> 128` caractères.
  - Exécuter **100 000 itérations** de `SHA-256` : `digest_0 = SHA256(format!("{salt}:{secret}"))`, puis `digest_i = SHA256(digest_{i-1} || ":" || salt)`.
  - Retourner le hexadécimal minuscule (64 caractères).
- `verify_secret(secret: &str, salt: &str, expected_hex: &str) -> bool` :
  - Comparaison en temps constant octet par octet (`diff |= a ^ b`).
- **Règle absolue :** `pin_salt` et `pin_hash` ne sont **JAMAIS** sérialisés ni exposés dans aucune réponse CLI, RPC, bootstrap ou log. Seul le booléen `has_pin: bool` est exposé sur `AccountSummary`.

### 1.4 Modèles `CollaborationPreferences` et `ChannelDna` (`src/workspace_hub/mod.rs`)

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyMode {
    Autopilot,   // Agent exécute seul, sollicite uniquement sur choix/blocages critiques (défaut)
    Guided,      // Agent demande une validation rapide à chaque jalon majeur
    ReviewAll,   // Agent soumet chaque étape avant de passer à la suivante
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CollaborationPreferences {
    pub autonomy_mode: AutonomyMode,
    pub preferred_language: String,         // défaut: "fr"
    pub decision_style: String,             // ex. "concise" | "detailed"
    pub auto_open_review_timecode: bool,    // défaut: true
    pub agent_directives: Vec<String>,      // max 20 règles courtes apprises/écrites par l'utilisateur
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChannelDna {
    pub editorial_promise: String,          // promesse / angle unique de la chaîne
    pub target_audience: String,            // audience cible
    pub target_duration_sec: u32,           // défaut: 600 (borné 15..=7200)
    pub target_cut_interval_sec: f32,       // rythme visuel moyen cible, défaut: 3.5 (borné 0.5..=30.0)
    pub target_lufs: f32,                   // cible loudness, défaut: -14.0 (borné -24.0..=-8.0)
    pub default_world_id: Option<String>,   // ex. "doc-paper", "tech-neon" (compatible Stage Director D2)
    pub default_recipe_id: Option<String>,  // ex. "documentary-story", "data-explainer"
    pub tone_keywords: Vec<String>,         // max 12 mots-clés de ton
    pub avoid_rules: Vec<String>,           // max 20 interdits éditoriaux/visuels
    pub preferred_skills: Vec<String>,      // max 20 skills privilégiés de la niche
    pub reference_notes: String,            // notes libres de direction artistique (max 4000 chars)
}
```

### 1.5 Règles de validation métier strictes
- `handle` : 2..=32 caractères ASCII `[a-z0-9_-]`, normalisé en minuscules, unique dans `workspace_accounts`.
- `display_name` : 1..=80 caractères après trim.
- `channel.name` : 1..=80 caractères après trim ; `channel.slug` auto-dérivé si omis (`[a-z0-9-]`, 2..=48 caractères, unique par compte).
- `target_format` : `"16:9"` ou `"9:16"` uniquement.
- `accent_color` / `avatar_color` : format `#RRGGBB` valide (repli sur couleur par défaut si vide, rejet si invalide).
- `project_role` dans `workspace_channel_projects` : `"production"` ou `"benchmark"` uniquement.
- **Verrouillage de session (`locked == true`) :**
  - Si le compte actif a un PIN (`has_pin == true`) et est verrouillé (`workspace.session_locked == "true"`), toute mutation de chaîne/profil ou changement de compte sans PIN valide est refusée avec code `"account_locked"`, **sauf** `workspace.account.unlock` / `workspace.account.login` / `workspace.status`.
  - Si un compte n'a **pas** de PIN (`has_pin == false`), `lock` retourne une erreur claire `"Définissez d'abord un code PIN ou mot de passe pour verrouiller ce compte."` et le changement vers ce compte réussit directement sans secret.
  - Impossible de supprimer ou d'archiver la dernière chaîne active d'un compte.

---

## Étape 2 — Parité 100 % Agent-First : CLI `workspace *`, RPC `workspace.*`, Schémas v1 & Registre SSOT

### 2.1 Schémas JSON v1 (`native/track-content-desktop/schemas/`)
Créer 2 schémas stricts Draft 2020-12 (`additionalProperties: false` au niveau racine) et les enregistrer dans `SCHEMAS` de `src/agent_cli/schemas.rs` :
1. `workspace-account-request.v1.schema.json` (`handle`, `display_name`, `email?`, `avatar_color?`, `pin?`, `collab_preferences?`).
2. `workspace-channel-request.v1.schema.json` (`account_id?`, `name`, `slug?`, `niche_topic?`, `language?`, `target_format?`, `description?`, `accent_color?`, `dna?`).

### 2.2 Commandes CLI (`src/agent_cli/workspace.rs` + branchement dans `src/agent_cli.rs`)
Exposer ces 11 routes déterministes (toutes sortent du JSON propre via `super::print_json` et notifient UI v2 via `crate::ui_bridge::cli_notify` sur mutation) :
1. `workspace status` — état complet : compte actif, verrou, chaîne active + ADN, compteurs comptes/chaînes/projets.
2. `workspace account list` — liste de tous les comptes (`AccountSummary[]`, jamais de hash).
3. `workspace account create <request.json>` — crée un compte (validé contre les règles v1) et peut l'activer avec `--activate`.
4. `workspace account login <handle-or-id> [--pin <secret>]` — bascule sur ce compte (vérifie le PIN si `has_pin == true`), déverrouille la session et sélectionne sa chaîne par défaut.
5. `workspace account update <account-id> <request.json>` — met à jour `display_name`, `email`, `avatar_color`, `collab_preferences` et/ou `pin` (avec `current_pin` requis si déjà protégé).
6. `workspace account lock` / `workspace account unlock --pin <secret>` — verrouille ou déverrouille le compte actif.
7. `workspace channel list [--account-id <id>] [--include-archived]` — liste les chaînes/niches du compte actif (ou spécifié) avec nombre de projets rattachés.
8. `workspace channel create <request.json> [--activate]` — crée une nouvelle chaîne/niche avec son `ChannelDna`.
9. `workspace channel activate <channel-id>` — active la chaîne (doit appartenir au compte actif et ne pas être archivée).
10. `workspace channel update <channel-id> <request.json>` — met à jour métadonnées, `dna` ou `archived: bool`.
11. `workspace channel assign-project <project-id> <channel-id> [--role production|benchmark]` — rattache un projet existant à une chaîne/niche et un rôle.

### 2.3 Handlers RPC UI v2 (`src/ui_bridge/workspace_hub.rs` + dispatch dans `src/ui_bridge/handlers.rs`)
Exposer les 11 méthodes RPC correspondantes (1:1 avec la CLI, chaque mutation pousse `PushEvent::new("workspace.changed", summary)`) :
- `workspace.status`
- `workspace.account.list`
- `workspace.account.create`
- `workspace.account.login`
- `workspace.account.update`
- `workspace.account.lock`
- `workspace.account.unlock`
- `workspace.channel.list`
- `workspace.channel.create`
- `workspace.channel.activate`
- `workspace.channel.update`
- `workspace.channel.assign_project`

### 2.4 Registre SSOT (`src/agent_registry/catalog_cli_workspace.rs`)
Enregistrer les 11 commandes CLI sous `Domain::Settings` (comptes/auth) et `Domain::Projects` (chaînes/niches/affectations) — **ne pas modifier l'enum `Domain` afin de préserver la compatibilité stricte de `agent-command-index.v1.schema.json`** — avec :
- `id` en `cli.workspace.*` (`cli.workspace.status`, `cli.workspace.account.list`, `cli.workspace.account.create`, `cli.workspace.account.login`, `cli.workspace.account.update`, `cli.workspace.account.lock`, `cli.workspace.account.unlock`, `cli.workspace.channel.list`, `cli.workspace.channel.create`, `cli.workspace.channel.activate`, `cli.workspace.channel.update`, `cli.workspace.channel.assign_project`),
- `ui_rpc_equivalents` contenant **exactement** le nom de chaque méthode `workspace.*` ci-dessus afin que `agent_full_coverage_contract` passe à 100 % sans ajouter aucune exception dans `ALLOWED_UNMAPPED_RPCS`,
- `schema_id` pointant vers `Some("workspace-account-request.v1")` / `Some("workspace-channel-request.v1")` sur les commandes de création/mise à jour,
- `keywords` bilingues FR/EN (`compte`, `account`, `login`, `niche`, `chaine`, `channel`, `dna`, `adn`, `workspace`, `autopilot`, `benchmark`).

---

## Étape 3 — Interface UI v2 Svelte 5 (Coque discrète + Modale Multi-Niches & Comptes)

### 3.1 Store dédié (`resources/ui-v2/src/lib/workspaceHub.svelte.ts`, < 16 Ko)
- Gère l'état réactif `$state` : `activeAccount`, `activeChannel`, `accounts`, `channels`, `projectChannelMap: Record<string, { channelId: string; role: 'production' | 'benchmark' }>`, `locked`, `loading`, `error`, `modalOpen`, `modalTab: 'account' | 'channels' | 'projects'`, `filterSidebarByChannel: boolean` (défaut `false` afin de ne jamais surprendre un utilisateur existant, activable en 1 clic dans la Sidebar).
- Méthodes : `hydrateFromBootstrap(summary)`, `refresh()`, `applyPush(payload)`, `openModal(tab?)`, `closeModal()`, `loginAccount(accountId, pin?)`, `createAccount(payload)`, `updateAccount(accountId, payload)`, `lockAccount()`, `unlockAccount(pin)`, `createChannel(payload)`, `activateChannel(channelId)`, `updateChannel(channelId, payload)`, `assignProject(projectId, channelId, role?)`, `projectBelongsToActiveChannel(projectId): boolean`.
- Utiliser `$state.snapshot(...)` avant tout clonage d'objet issu d'un store `$state`.

### 3.2 Intégration Coque (`Titlebar.svelte`, `PopoverHost.svelte`, `Sidebar.svelte`, `App.svelte`)
1. **`Titlebar.svelte` :** dans `.tb-center` (juste à gauche de `.project-capsule`), ajouter un bouton compact `.workspace-capsule` affichant une pastille colorée (`activeChannel.accentColor`), le nom de la chaîne active (`activeChannel.name`) et le badge du compte (`activeAccount.displayName` + cadenas si verrouillé). Un clic ouvre `app.openPopover('workspace-switcher', event.currentTarget)`.
2. **`PopoverHost.svelte` :** ajouter la branche `{:else if pop.kind === 'workspace-switcher'}` :
   - En-tête : compte actif (`displayName` + `@handle`) + bouton *Gérer comptes & ADN…* (ouvre `workspaceHub.openModal('account')`).
   - Section **Chaînes / Niches** : liste cliquable des chaînes actives du compte avec pastille couleur + compteur de projets + coche sur la chaîne active (changement de niche en 1 clic).
   - Actions rapides : *+ Nouvelle chaîne / niche…* (`openModal('channels')`), *Verrouiller* (si `hasPin`).
3. **`Sidebar.svelte` (tiroir `projects`) :** juste sous la barre de recherche projets, ajouter un mini-sélecteur 2 boutons (`Toutes les niches` | `<activeChannel.name>`) pilotant `workspaceHub.filterSidebarByChannel` et filtrant `filteredActive` / `filteredArchived` via `workspaceHub.projectBelongsToActiveChannel(row.project_id)`.
4. **`App.svelte` :**
   - Appeler `workspaceHub.hydrateFromBootstrap(app.data.workspace)` dès que `app.data?.workspace` est disponible.
   - Si `workspaceHub.modalOpen || workspaceHub.locked`, monter paresseusement `WorkspaceHubModal.svelte` via `<AsyncView loader={loadWorkspaceHubModal} />`.

### 3.3 Modale `WorkspaceHubModal.svelte` (< 28 Ko, 100 % `tokens.css` Clair & Sombre)
- **Mode verrouillé (`workspaceHub.locked === true`) :** écran de déverrouillage épuré (avatar + nom du compte, champ mot de passe/PIN, bouton *Déverrouiller*, lien *Changer de compte*).
- **Mode ouvert (`workspaceHub.modalOpen === true`) :** 3 onglets clairs :
  1. **Compte & Collaboration :** sélecteur/changement de compte (avec champ PIN si protégé), formulaire *Créer un compte*, réglage du **Mode d'autonomie agent** (`Autopilote` / `Guidé` / `Revue complète`), directives personnelles pour les agents (liste éditable), et gestion du verrou PIN.
  2. **Chaînes & ADN de niche :** liste des chaînes du compte + bouton *+ Nouvelle niche* + éditeur complet de la chaîne sélectionnée (nom, thématique/niche, langue, format `16:9`/`9:16`, couleur, promesse éditoriale, audience, durée cible, rythme visuel en secondes, cible LUFS, World Stage Director par défaut, recette par défaut, mots-clés de ton, règles à éviter, archivage).
  3. **Projets de la niche :** liste des projets actifs du dépôt avec badge de leur niche actuelle et menu déroulant permettant de réaffecter n'importe quel projet vers une chaîne/niche et un rôle (`production` ou `benchmark`) en 1 clic.

---

## Étape 4 — Tests Obligatoires & Portes de Validation Séquentielles

### 4.1 Tests unitaires obligatoires dans `src/workspace_hub/store.rs` (min. 7 tests)
1. `default_workspace_bootstraps_idempotently_without_locking` : ouvre une DB isolée (`Database::open_at`), vérifie la création automatique d'`acc_default` et `ch_default`, `locked == false`, et que deux appels successifs ne dupliquent rien.
2. `pin_hashing_uses_unique_salt_verifies_and_never_leaks_hash` : crée un compte avec PIN, vérifie qu'un mauvais PIN échoue, qu'un bon PIN réussit, que deux comptes avec le même PIN ont des sels/hashes distincts, et que la sérialisation JSON de `AccountSummary` ne contient jamais le PIN ni le hash.
3. `lock_blocks_mutations_until_valid_unlock` : verrouille un compte protégé par PIN, vérifie que `create_channel` et `update_channel` retournent `account_locked`, puis réussissent après `unlock` avec le bon PIN.
4. `channels_are_strictly_isolated_per_account_with_unique_slugs` : crée deux comptes (`alice`, `bob`) avec chacun leurs chaînes/niches, vérifie qu'Alice ne voit jamais les chaînes de Bob, que le slug est unique par compte (mais autorisé en doublon entre deux comptes différents) et qu'on ne peut pas archiver la dernière chaîne active.
5. `channel_dna_persists_and_clamps_numeric_bounds` : sauvegarde et relit un `ChannelDna` complet (`target_duration_sec`, `target_cut_interval_sec`, `target_lufs`, `default_world_id`, `avoid_rules`, `tone_keywords`) et vérifie le rejet/bornage propre des valeurs hors limites.
6. `project_assignment_supports_production_and_benchmark_roles` : assigne un projet à une niche avec `role = "benchmark"`, puis le déplace vers une autre niche avec `role = "production"`, et vérifie la projection `project_channel_map`.
7. `workspace_request_payloads_validate_against_v1_schemas` : valide avec `jsonschema::validator_for` des payloads réels contre `workspace-account-request.v1.schema.json` et `workspace-channel-request.v1.schema.json`.

### 4.2 Portes bloquantes (exécuter séquentiellement — TOUTES code retour 0)
1. **Contrôle garde-fous & tailles :**
   - Vérifier que `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts` et `scripts/bridge-watch.ps1` sont **non modifiés**.
   - Vérifier les tailles exactes en octets : **0 fichier Rust > 204 800 o**, **0 fichier UI v2 > 46 080 o**, **0 `#[allow(dead_code)]` ajouté**.
2. **UI v2 :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
   -> **0 erreur svelte-check**, `dist/` reconstruit.
3. **Rust Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
   -> **code 0 (0 warning, 0 erreur)**.
4. **Tests ciblés + contrats :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_hub --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2 -- --test-threads=1
   ```
   -> **100 % PASS**.
5. **Smoke test CLI lecture seule (sur le binaire debug compilé) :**
   ```powershell
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- workspace status
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- agent search "niche compte chaine"
   ```
   -> **code 0**, JSON valide avec compte par défaut, chaîne par défaut et commandes `cli.workspace.*` remontées en tête.
6. **Porte de maintenance unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   ```
   -> **PASS** sur toutes les portes actives.
7. **Rapport obligatoire :** écrire `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N1-REPORT.md` avec : liste des fichiers créés/modifiés + tailles exactes en octets, résultats de chaque porte, sortie JSON des smoke tests CLI et confirmation de 0 régression sur les fichiers protégés.
