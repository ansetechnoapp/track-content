# Spécification Exécutable — Création de Projets 100 % Rust Natif (Sans `pnpm dev` ni Bun)

Date : 2026-12-13  
Objectif : **Supprimer définitivement la dépendance au serveur web local (`pnpm dev` / `localhost:3100`) et au script Bun (`tools/project-dossier-manager.mjs`) lors de la création de nouveaux projets**, afin que `channel-plan launch`, `projects preview-create`, `projects create --confirm` et le modal UI v2 *Nouveau projet* fonctionnent 100 % hors-ligne, à froid, en Rust natif.

---

## 0. Règles Non Négociables & Fichiers Protégés

1. **Fichiers protégés (0 octet modifié — vérifier SHA-256 avant/après) :**
   - `native/track-content-desktop/Cargo.toml`
   - `native/track-content-desktop/Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json`
   - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage.rs` *(plafond ~200 Ko — ne rien y ajouter !)*
   - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
   - `scripts/bridge-watch.ps1`
   - `native/track-content-desktop/src/active_planner/tests.rs`
2. **Zéro changement UI v2 requis :** le contrat JSON renvoyé par `crate::project_coordinator::run(title, preview)` reste strictement compatible avec `ProjectCreateModal.svelte`, `src/ui_bridge/handlers/projects_handlers.rs`, `src/agent_cli/projects.rs` et `src/channel_plan/launch.rs`.
3. **Zéro `#[allow(dead_code)]`** ajouté, **0 avertissement Clippy (`-D warnings`)**, fichiers Rust `< 200 Ko`.
4. **Ne pas toucher au vrai dossier `project/` du dépôt** pendant l'implémentation ni pendant les tests (tous les tests s'exécutent dans `std::env::temp_dir()` isolé et nettoient leur dossier temporaire). La création réelle du projet EP01 (ASML) interviendra juste après via `EP01-ASML-SCRIPT-PHASE-SPEC.md`.

---

## 1. Architecture Cible (`src/project_coordinator/`)

Remplacer le fichier unique `native/track-content-desktop/src/project_coordinator.rs` par un module répertoire modulaire (aucune modification nécessaire dans `src/desktop_main.rs`, `src/channel_plan/launch.rs`, `src/ui_bridge/handlers/projects_handlers.rs` ni `src/agent_cli/projects.rs` grâce à la conservation exacte de la signature `pub fn run(title: &str, preview: bool) -> Result<Value, String>`) :

### 1.1 `native/track-content-desktop/src/project_coordinator/mod.rs`
- Déclare `mod index_md;`, `mod native_create;`, et `#[cfg(test)] mod tests;`.
- Expose :
  - `pub fn run(title: &str, preview: bool) -> Result<Value, String>`
- Comportement :
  - Par défaut (**toujours**), appelle `native_create::run_native(title, preview)`.
  - Uniquement si la variable d'environnement `TRACK_CONTENT_LEGACY_COORDINATOR` vaut exactement `"1"`, délègue à la fonction privée `run_legacy_bun(title, preview)` (qui conserve l'ancien appel à `tools/project-dossier-manager.mjs` pour rétrocompatibilité explicite, sans aucun code mort).

### 1.2 `native/track-content-desktop/src/project_coordinator/native_create.rs`
- **Lecture préalable obligatoire (lecture seule) :** inspecter le `CREATE TABLE ... project_registry` dans `src/storage.rs` pour vérifier les colonnes exactes et toute contrainte `CHECK` sur `link_status` (utiliser une valeur strictement valide, par exemple `"unverified"` ou `"missing"`, cohérente avec `project_registry_sync.rs`).
- **Validation du titre :**
  - Rejeter si `title.is_empty() || title.trim() != title || title.chars().count() > 120 || title.contains(['\r', '\n'])` avec : `"Un titre exact de 1 à 120 caractères est requis."`
- **Résolution de la racine canonique :**
  - Appeler `crate::project_root::discover_canonical_project_root()?`.
- **Calcul déterministe du prochain `folderId` et détection de doublon :**
  - Lire `project/Index.md` pour extraire `Dernier identifiant attribué` (via `index_md::read_last_assigned`).
  - Parcourir les dossiers numériques (`len >= 8 && all ascii_digit`) sous `root` :
    - Calculer `max_folder = max(max_dir_num, last_assigned)` puis `next_folder_id = format!("{:08}", max_folder + 1)`.
    - Lire chaque `Info.md` existant (ou via `crate::project_registry_sync::read_canonical_projects_for_display_at(&root, &[])`) et vérifier qu'aucun projet existant n'a le même titre (comparaison trim + `to_lowercase()`). Si doublon trouvé, retourner une erreur claire en français (`"Un projet portant ce titre existe déjà dans le registre canonique."`).
- **Identifiant Studio :**
  - Générer `project_id = format!("projet-{}", uuid::Uuid::new_v4())`.
- **Mode `preview == true` (lecture seule stricte — 0 écriture disque, 0 écriture SQLite) :**
  - Retourner un reçu JSON :
    ```json
    {
      "mode": "native_rust",
      "preview": true,
      "created": false,
      "folderId": "00000017",
      "projectId": "projet-...",
      "title": "<title>",
      "draftId": null,
      "projectDir": "<chemin_complet>",
      "canonicalRoot": "<chemin_root>"
    }
    ```
- **Mode `preview == false` (création atomique locale) :**
  1. Créer le répertoire `root.join(&folder_id)` avec `fs::create_dir` (refuser si le dossier existe déjà).
  2. Écrire atomiquement (fichier temporaire `.pending` + `fs::rename`) les **4 documents canoniques** attendus par `src/dossiers.rs` et `src/project_registry_sync.rs` :
     - **`Info.md`** — respecter **au caractère près** les préfixes parsés par `project_registry_sync.rs` :
       ```markdown
       # Informations du projet — dossier `<folderId>`

       ## Identité et liaison

       - Identifiant local du dossier : `<folderId>`
       - Titre exact du projet : `<title>`
       - Identifiant Studio (`projectId`) : `<projectId>`
       - Identifiant CapCut (`draftId`) : 
       - Statut du projet : actif
       - État de la liaison : Natif Desktop (création locale Rust, sans CapCut)
       - Dernier contrôle : <YYYY-MM-DD>

       ## Production

       - Catégorie : À classer
       - Sujet : À préciser
       - Type de contenu : À renseigner
       - Niche : À préciser
       - Ligne éditoriale : À préciser
       - Format : Vidéo longue 16:9
       - Durée cible : À définir
       - Éditeur final : Track Content Desktop
       - Destination / canal : YouTube

       ## Direction et précisions

       - Style : À préciser
       - Public : À préciser
       - Promesse : À préciser
       - Prompt pack : [Prompts.md](./Prompts.md)
       - Progression : [plan.md](./plan.md)
       - Avis de l’utilisateur : [users.md](./users.md)
       ```
       *(Note : la ligne `- Identifiant CapCut (\`draftId\`) : ` sans valeur après ` : ` garantit que `info_value` retourne `""`, donc `draft_id = None` dans `project_registry_sync.rs`.)*
     - **`plan.md`** — canevas propre UTF-8 avec le titre du projet et la date du jour.
     - **`Prompts.md`** — canevas propre UTF-8 avec le titre du projet.
     - **`users.md`** — fichier de retours utilisateur initial propre (`# Retours utilisateur — dossier \`<folderId>\`\n\n`).
  3. Mettre à jour `project/Index.md` atomiquement via `index_md::append_native_project(...)`.
  4. Enregistrer immédiatement le projet dans SQLite (`project_registry`) via `crate::storage::Database::open()?` :
     - Utiliser `INSERT OR REPLACE INTO project_registry (folder_id, project_id, title, draft_id, archived, link_status, observed_capcut_title, link_issue, source_fingerprint, updated_at_ms) VALUES (?1, ?2, ?3, NULL, 0, ?4, NULL, NULL, ?5, ?6)`.
     - `source_fingerprint` : empreinte SHA-256 hex (64 caractères) calculée sur `folder_id|project_id|title`.
     - `updated_at_ms` : timestamp Unix en millisecondes.
     - En cas d'échec à l'étape 3 ou 4, tenter un nettoyage propre (`fs::remove_dir_all(&project_dir)`) avant de renvoyer l'erreur (rollback best-effort).
  5. Retourner le reçu JSON :
     ```json
     {
       "mode": "native_rust",
       "preview": false,
       "created": true,
       "folderId": "00000017",
       "projectId": "projet-...",
       "title": "<title>",
       "draftId": null,
       "projectDir": "<chemin_complet>",
       "canonicalRoot": "<chemin_root>"
     }
     ```
- **Testabilité propre :** séparer une fonction `pub(super) fn run_native_at(root: &Path, database: &Database, title: &str, preview: bool) -> Result<Value, String>` appelée par `run_native` (qui ouvre `discover_canonical_project_root()` + `Database::open()`).
- **Date ISO sans nouvelle dépendance :** calculer `YYYY-MM-DD` avec les crates déjà présentes dans `Cargo.toml` (vérifier si `chrono` ou `time` est déjà présent dans `Cargo.toml`, sinon conversion civile standard depuis `SystemTime::UNIX_EPOCH` en ~12 lignes de Rust pur — **ne jamais modifier `Cargo.toml`**).

### 1.3 `native/track-content-desktop/src/project_coordinator/index_md.rs`
Helper pur et atomique sur `project/Index.md` :
- `pub(super) fn read_last_assigned(index_text: &str) -> u64` : extrait le nombre après `Dernier identifiant attribué` (ex. `` `00000016` `` -> `16`).
- `pub(super) fn update_index_for_native_project(index_text: &str, folder_id: &str, project_id: &str, title: &str, iso_date: &str) -> Result<String, String>` :
  1. Insère la nouvelle ligne à la fin de la table `## Dossiers locaux` (juste avant la prochaine section `## `) :
     `| [<folder_id>](./<folder_id>/Info.md) | \`<escaped_title>\` | Non classé | \`<project_id>\` | \`À renseigner\` | Natif Desktop (création locale Rust) |`
  2. Met à jour la ligne `- Dernier identifiant attribué : \`<folder_id>\`` et `- Prochain identifiant : \`<next_plus_1>\``.
  3. Met à jour la date de l'en-tête `## État du registre — <iso_date>` si présent, et incrémente les compteurs `| Dossiers-projets à la racine | N |` et `| Dossiers dont la correspondance Studio est documentée | N |` (sans toucher aux compteurs D1/CapCut ni aux paragraphes narratifs).
  4. Refuse si le `folder_id` est déjà présent dans `## Dossiers locaux`.
- `pub(super) fn write_atomic(target: &Path, content: &str) -> Result<(), String>` : écrit `<target>.<uuid>.pending` puis `fs::rename`.

### 1.4 Contrat de parité (`src/ui_bridge/parity_contract_tests.rs`)
- Ajouter les 4 nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
  - `"src/project_coordinator/mod.rs"`
  - `"src/project_coordinator/native_create.rs"`
  - `"src/project_coordinator/index_md.rs"`
  - `"src/project_coordinator/tests.rs"`

---

## 2. Suite de Tests Hors-Ligne (`src/project_coordinator/tests.rs`)

Écrire **8 tests déterministes** dans un dossier `std::env::temp_dir()` unique (nettoyé en fin de test) contenant `AGENTS.md` + `Index.md` réaliste + une base SQLite temporaire isolée :

1. `title_validation_rejects_empty_untrimmed_multiline_and_overlong`
2. `preview_is_strictly_read_only_and_computes_next_folder_id` (vérifie 0 dossier créé, `Index.md` inchangé, 0 ligne SQLite, `folderId == "00000017"` après `00000016`)
3. `create_writes_canonical_folder_four_docs_index_and_sqlite_row` (vérifie `Info.md`, `plan.md`, `Prompts.md`, `users.md`, `Index.md`, et `database.list_project_registry(false)`)
4. `created_native_project_is_readable_by_project_registry_sync` (`crate::project_registry_sync::read_canonical_projects_at(&root, &cached)` retourne le projet avec `draft_id == None`, `archived == false`, `title` exact, zéro warning)
5. `create_rejects_duplicate_title_case_insensitively`
6. `consecutive_creates_increment_folder_id_and_index_counters` (`00000017` puis `00000018`, compteurs `Index.md` mis à jour à chaque fois)
7. `index_md_preserves_existing_rows_and_prose_paragraphs`
8. `channel_plan_launch_creates_native_project_offline_without_pnpm_dev` (utilise `crate::project_root::test_env::ProjectRootEnvGuard::set(&root)` + un `ChannelPlanStore` temporaire pour vérifier que `launch_item` crée le projet nativement sans aucun serveur web ni Bun, lie le `projectId`, passe le sujet en `in_production` et instancie le plan de 18 étapes).

---

## 3. Portes de Validation Obligatoires (dans l'ordre)

Exécuter séquentiellement et rapporter le résultat exact de chaque porte :

1. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **PASS (0 warning)**
2. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop project_coordinator --jobs 2` → **PASS (8/8)**
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop project_registry_sync --jobs 2` → **PASS**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop channel_plan --jobs 2` → **PASS**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
6. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **PASS** *(met à jour `target/debug/track-content-desktop.exe` pour la suite immédiate)*
7. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (6/6, FAIL: 0, WARN: 0)**
8. Vérification lecture seule en CLI réelle (sans écriture) :
   `native/track-content-desktop/target/debug/track-content-desktop.exe projects preview-create "Test Apercu Natif"`
   → doit répondre instantanément en JSON avec `"mode": "native_rust"`, `"preview": true`, `"folderId": "00000017"` et **sans aucune erreur `pnpm dev`** (et sans créer de dossier sur disque).

---

## 4. Rapport d'Exécution (pour Audit Cloud)

Écrire le compte-rendu concis et vérifiable dans :
`native/track-content-desktop/docs/niche-bootstrap/NATIVE-PROJECT-CREATE-REPORT.md`

Contenu attendu :
1. Liste des fichiers créés/supprimés/modifiés avec leur taille exacte en octets.
2. Confirmation SHA-256 des 10 fichiers protégés (0 octet modifié) et 0 `#[allow(dead_code)]`.
3. Tableau des 8 portes de validation avec sorties exactes.
4. Sortie JSON exacte du test lecture seule `projects preview-create "Test Apercu Natif"` confirmant que `pnpm dev` n'est plus requis.
5. Confirmation que `project/` du dépôt n'a reçu aucune écriture durant ce lot (`git status --short`).
