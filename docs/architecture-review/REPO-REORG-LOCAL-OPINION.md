# Réorganisation de la racine en `backend/` et `frontend/` : avis local

Audit en lecture seule du 27 décembre 2026, sur `main` à `e8b723de`, arbre Git propre. Aucun fichier existant n'a été déplacé ni modifié. Seul ce rapport a été ajouté.

Nature des chiffres : les comptes de fichiers viennent de `git ls-files` et `git grep`, les tailles d'une lecture du disque. Ce qui n'a pas été vérifié est regroupé en section 7.

---

## 1. Avis en bref

1. **La séparation est faisable, à condition de garder la même profondeur de dossiers.** Je recommande `backend/desktop/` et `frontend/desktop-ui/`. Le logiciel remonte partout de deux niveaux pour trouver la racine (`../..`). `native/track-content-desktop` et `backend/desktop` ont tous deux deux niveaux : ces remontées restent justes sans y toucher.
2. **`app/` n'est pas du code mort.** Le site web n'est plus le produit, mais 49 des 73 fichiers de `app/domain/` sont importés par les scripts de `tools/`, que le Desktop lance. Supprimer `app/` aujourd'hui casserait le Desktop et son paquet d'installation.
3. **`tools/` fait partie du backend, mais doit bouger en dernier.** C'est le dossier le plus couplé : compilé dans le binaire, utilisé comme repère pour trouver la racine, et copié tel quel dans le paquet.
4. **`project/`, `medias/`, `memory/` et `templates-hub/` restent à la racine.** Ce sont des données et des registres, ni du backend ni du frontend.
5. **Ne pas couper le site web en deux.** `app/` mélange pages, API et accès D1. Soit il part en bloc dans `frontend/web/`, soit il est archivé. Je recommande l'archivage, après extraction de `app/domain/`.
6. **Avant tout déplacement, faire accepter les deux arborescences par le code.** C'est ce qui permet de déplacer sans période cassée et de revenir en arrière facilement.

**Point critique sur le projet lui-même :** l'essentiel du gain de lisibilité vient du nettoyage (lots 1 et 2), peu risqué. Le déplacement du Desktop touche 82 fichiers de code et de configuration et n'apporte aucune fonction. Il est défendable, mais il faut le faire pendant une période sans autre chantier ouvert.

---

## 2. Actif, encore porteur ou mort

### 2.1 Ce qui est actif

| Zone | Fichiers suivis | Preuve |
|---|---:|---|
| `native/track-content-desktop/` | 1 912 | 174 commits sur `src/` et 62 sur `ui-v2` depuis le 28 septembre |
| `tools/` | 221 | 82 commits sur la même période ; registre de 118 scripts, dont tous les fichiers `tools/` cités existent |
| `scripts/` | 9 | pont Drive, contrôle des consignes, synchronisation des skills |
| `project/`, `medias/`, `memory/`, `templates-hub/` | 1 326 / 56 / 504 / 27 | registre, médias, mémoire, gabarits |

### 2.2 Le site web : hors du produit, mais encore porteur

Concerne `app/`, `worker/`, `db/`, `drizzle/`, `types/`, `public/`, `next.config.ts`, `vite.config.ts`, `wrangler.jsonc`, `drizzle.config.ts`, `postcss.config.mjs`, `next-env.d.ts`, `cloudflare-workers.d.ts`, `worker-configuration.d.ts` et `.openai/`.

**Signes d'abandon**
- Le Desktop n'intègre pas le site et ne le démarre pas (règle 02). Dans le Rust, il ne reste que des libellés `/tools?tool=…` dans `src/tool_catalog.rs`.
- Le fichier de la base D1 locale n'a pas été modifié depuis le **24 novembre 2026**.
- Les projets `00000017` à `00000020` ont été créés par le code Rust (`project_coordinator/native_create.rs`), sans D1 ni CapCut. L'ancien passage par Bun ne sert plus que si `TRACK_CONTENT_LEGACY_COORDINATOR=1`.
- `worker/` n'a pas changé depuis le 30 août.

**Signes contraires**
- `9d7f7838`, du **27 décembre**, ajoute au site des routes et écrans de niches, et la commande `channel-niche-manager.mjs sync-web`.
- `project/AGENTS.md` exige encore D1 et `/tools` pour contrôler la parité du registre. `project-dossier-manager.mjs` refuse de fonctionner sans `pnpm dev`.
- `docs/INDEX.md` présente toujours `/tools` comme la surface de maintenance prioritaire.

**Conclusion :** les consignes et la pratique se contredisent. La création de projets se passe déjà de D1, mais l'audit officiel la réclame toujours. Il faut trancher cela avant d'archiver le site.

### 2.3 Répartition de `app/` (302 fichiers)

| Partie | Statut | Destination |
|---|---|---|
| 49 fichiers de `app/domain/` et `app/lib/motion-export-canvas.ts` | **Actifs** : importés par `tools/` | `backend/domain/` |
| 24 autres fichiers de `app/domain/` | Utilisés par le site ou les tests seulement | suivent le site |
| Pages, composants, store, API, serveur | Site web | archivage, ou `frontend/web/` en bloc |
| `content-atlas-v4.tsx`, `speech-remover.tsx`, `hyperframes-inline-preview.tsx`, `seekable-frame-hyperframes/`, etc. (15 fichiers) | Atteints par aucune route ni aucun script d'après l'analyse | candidats à la suppression, à relire un par un |

Dans l'autre sens, le site importe 7 modules de `tools/`.

### 2.4 `tools/` : 209 fichiers de code hors tests

- 160 sont atteints depuis le Desktop, 25 seulement depuis `package.json` ou le site.
- 24 ne sont atteints par aucun des deux. Parmi eux, 5 manifestes d'exemple sont cités par les skills : **à garder**. Les vrais candidats sont surtout :
  - sondes ponctuelles : `capcut-native-probe.cpp`, `capcut-qml-probe.cpp`, `lyra-cli-probe.cpp` ;
  - migrations et essais terminés : `migrate-capcut-speech-spaces.mjs`, `seed-streetball-prompts.*`, `render-vectorization-test.mjs` ;
  - `verify-production.mjs`, `speech-composition-runner.mjs`, `project-dossier-desktop-runner.mjs`, `capcut-export-diagnostic.mjs`.
- `capcut_adapters.py` et `capcut_transitions.py` figurent dans ces 24, mais l'analyse ne suit pas les imports Python : **ne pas les supprimer sur cette base**.

### 2.5 Tests racine déjà en échec

Quatre fichiers de `tests/` lisent des écrans egui supprimés (`native/track-content-desktop/src/app/…`). Exécutés pendant l'audit :

| Fichier | Résultat |
|---|---|
| `capcut-export-contract.test.mjs` | 3 échecs sur 24 |
| `capcut-reuse-recovery-contract.test.mjs` | 1 échec sur 1 |
| `tools-cockpit-contract.test.mjs` | 1 échec sur 9 |
| `tts-voice-catalog-contract.test.mjs` | 1 échec sur 10 |

`pnpm test` ne peut donc pas être vert aujourd'hui. **Il faut une base verte avant de déplacer quoi que ce soit**, sinon on ne distinguera pas une casse nouvelle d'une ancienne. À l'inverse, la gate du Desktop est verte (6/6 dans le dernier rapport).

Autre fragilité : `pnpm test` charge `tsx`, qui n'est pas déclaré dans `package.json`. Il n'est présent que comme dépendance indirecte, et pourrait disparaître avec le site.

### 2.6 Environnements Python `.venv-*`

Tous sont ignorés par Git et ont encore au moins un appelant dans le code.

| Environnement | Taille | Utilisé par | Avis |
|---|---:|---|---|
| `.venv-web-research` | 405 Mo | recherche de médias, `scene-media-runner.mjs`, `script-visuals-orchestrator.mjs` | garder |
| `.venv-kokoro` | 873 Mo | catalogue Rust (`native_script_engine/catalog.rs:462`) et `registry/dsl.mjs` | garder, voix de secours |
| `.venv-ina-speech` | 1 884 Mo | analyse de parole, détection humaine | garder |
| `.venv-video-tools` | 319 Mo | vectorisation, contrôle CapCut | garder |
| `.venv-tts` | 21 Mo | secours Edge TTS (`native-tts-runner.mjs`) | garder, ou retirer avec ce secours |
| `.venv-otio` | 16 Mo | scripts `setup-otio` et `check-video-tools` | candidat au retrait |

**Un environnement Python ne se déplace pas proprement.** `python.exe` survit en général, mais `pip.exe` et `piper.exe` contiennent un chemin absolu, et le code appelle les deux. Il faut les recréer, pas les déplacer.

### 2.7 Nettoyage proposé avant réorganisation

**A. Suivi par Git : archiver ou retirer**

| Élément | Taille suivie | Proposition |
|---|---:|---|
| `Ecran/Ecran_V1.zip`, `Ecran_V2.zip` | 92,8 Mo | sortir du dépôt, copie hors Git |
| `analysis/` | 38,5 Mo | archive (aucune référence dans le code) |
| `assets/porte_qui_nexistait_pas/` | 5,5 Mo | vers les médias du projet concerné |
| `examples/d1`, `repomix/` | faible | retirer |
| `scripts/bridge-watch.bak.ps1`, `bridge-watch.pre-ui-v2.bak.ps1` | faible | retirer : Git garde l'historique |
| `LOT-GOV1-REPORT.md`, `LOT-VR12-REPORT.md` | faible | `docs/archive/` |
| `OUTILS_VIDEO_OPEN_SOURCE.md` | faible | `docs/`, en corrigeant les liens de `docs/INDEX.md` et `memory/agents/` |
| `_templates/` | 7 Ko | `project/espace-editorial/`, après vérification des réglages Obsidian |

Retirer un fichier ne réduit pas `.git` (1 175 Mo) : l'historique le conserve. Je déconseille de réécrire l'historique pour cela.

**B. Non suivi : contenu à montrer avant toute suppression**
- Vides ou presque : `target/`, `output/`, `vibe_images/`, `hub-images/`, `.next/`, `.vinext/`, `.vite/`, `siso_result.json`.
- À trier par toi : `video.86605038.mp4`, `media/` (279 Mo), `generated_images/` (78 Mo), `freebuff-chat-*.md`, `work/` (208 Mo), `tmp/`.
- `.local/dola-browser-profiles/` : profil de navigateur, qui peut contenir une session ouverte.
- `.bridge-file-hashes.json`, `.bridge-snapshot.sha256`, `bridge-report.md` : datés du 1er décembre. Les deux premiers ne sont plus cités par le script actuel ; `bridge-report.md` l'est encore, ainsi que par `bridge-rollback.ps1`.

**C. À ne surtout pas supprimer par erreur**
- `.tmp/cef/` (3,9 Go) : utilisé par `browser-runtime/build.mjs`.
- `.wrangler/state/` : contient la **seule base D1 locale**. La sauvegarder avant d'archiver le site.
- `native/track-content-desktop/target/agent-updates/` : contient **l'exécutable lancé par le menu Démarrer**.
- `models/` et `tools/whisper/` : désignés par tes variables Windows `WHISPER_MODEL_PATH` et `WHISPER_CPP_BIN`.

Les quatre worktrees `codex/*` pointent vers des dossiers disparus, et leurs commits sont tous dans `main`. `git worktree prune` suffit.

---

## 3. Découpe `frontend/` et `backend/`

### 3.1 Arborescence recommandée

```text
track_content/
├─ AGENTS.md  CLAUDE.md  GEMINI.md  README.md
├─ package.json  pnpm-lock.yaml  pnpm-workspace.yaml
├─ .gitignore  .env.example  .github/
├─ .agents/  .claude/  .obsidian/
├─ backend/
│  ├─ desktop/          ← native/track-content-desktop, sans ui-v2
│  │  ├─ src/ crates/ schemas/ packaging/ tests/ docs/
│  │  ├─ browser-runtime/  agent-control/
│  │  └─ resources/     (editing-studio, motion-runtimes, cloud-edge…)
│  ├─ domain/           ← la partie de app/domain utilisée par tools/
│  └─ tools/            ← tools/, en dernier
├─ frontend/
│  └─ desktop-ui/       ← native/track-content-desktop/resources/ui-v2
├─ project/  medias/  memory/  templates-hub/     (inchangés)
├─ docs/  design/  scripts/  tests/
└─ dossiers ignorés : .venv-*, models/, work/, node_modules/, .tmp/
```

### 3.2 Pourquoi `backend/desktop` et pas `backend/`

Mettre `Cargo.toml` directement dans `backend/` ferait passer la profondeur de 2 à 1. Il faudrait alors corriger toutes les remontées, dont :
- `Invoke-MaintenanceGate.ps1`, `Build-DesktopPackage.ps1`, `Invoke-WorkspaceCleanup.ps1`, `Use-SourceDesktopShortcut.ps1` ;
- `worktree_runtime.rs:29`, `demo_media.rs:21`, `template_playbook.rs:638`, `template_manifest.rs:1502` ;
- les six `include_str!("../../../../tools/…")` ;
- tous les imports `../../../tools/` de `packaging/`, `agent-control/` et `browser-runtime/`.

Avec `backend/desktop`, ces chemins restent exacts tant que `tools/` est à la racine.

### 3.3 Ce que change la sortie de l'UI

L'UI est aujourd'hui **dans** le dossier du crate. En sortir touche huit points :

| Point | Emplacement | Correction |
|---|---|---|
| Intégration de `dist/` dans le binaire | `build.rs:26-52` | chemin vers `../../frontend/desktop-ui/dist`, y compris dans le `include_bytes!` généré et les `rerun-if-changed` |
| Service de `dist/` depuis le disque | `src/ui_bridge/mod.rs:386-401` | nouveau chemin de développement, en gardant `resources/ui-v2/dist` pour le paquet installé |
| Couleurs lues par le navigateur | `browser-runtime/src/keyboard_relay.rs:269` | nouveau chemin vers `tokens.css` |
| Moteur de scène généré | `ui-v2/vite.config.ts:56` | écrire dans `../../backend/desktop/resources/motion-runtimes` |
| Tests de parité | `parity_contract_tests.rs` (plus de 130 chemins), `benchmark_e2e_tests.rs:558` | une seule fonction `ui_root()` au lieu des chemins répétés |
| Catalogue | `src/tool_catalog.rs:244` et `:935` | nouveaux chemins |
| Scripts | `Invoke-MaintenanceGate.ps1:46`, `Capture-PerfBaseline.ps1:155`, `bridge-watch.ps1:29`, `:97`, `:1630`, `:1683` | nouveau chemin |
| Paquet d'installation | `Build-DesktopPackage.ps1:297-307` | copier aussi l'UI : la compilation se fait depuis une copie du dossier Desktop, qui n'aurait plus de `dist/` |

**Piège silencieux :** WebView2 ne lit pas `dist/` directement. Il passe par un serveur local, qui cherche d'abord un `resources/ui-v2/dist` au-dessus de l'exécutable. Si un ancien `dist/` reste après le déplacement, le logiciel s'ouvrira avec **l'ancienne interface, sans erreur**. L'ancien dossier doit donc disparaître complètement, `node_modules` compris.

### 3.4 pnpm

- `pnpm-workspace.yaml` ne déclare aucun paquet : ce n'est pas un vrai workspace. L'UI a son propre verrou, et la CI l'installe avec `--ignore-workspace`.
- Garder ces deux verrous séparés pendant la réorganisation. Créer un vrai workspace serait un autre chantier.
- `package.json` reste à la racine : c'est l'entrée des 110 commandes, et le paquet d'installation le copie.

### 3.5 Pas de dossier `shared/` pour l'instant

Ce qui est réellement partagé entre l'UI et le Rust tient en peu d'éléments : `schemas/`, `tokens.css`, `catalog.ts` et `tc-scene-engine.js`. Chacun a déjà un propriétaire clair. Un `shared/` créé maintenant deviendrait un fourre-tout. Une fois le site archivé, `app/domain` n'a plus qu'un consommateur, `tools/` : sa place est `backend/domain/`.

---

## 4. Racine minimale

### 4.1 Doit rester à la racine

| Élément | Raison |
|---|---|
| `.git`, `.gitignore`, `.github/` | imposé par Git et GitHub |
| `AGENTS.md`, `CLAUDE.md`, `GEMINI.md` | lus à la racine par les agents |
| `.agents/`, `.claude/` | hooks appelés par `${CLAUDE_PROJECT_DIR}/.agents/hooks/…` ; skills générés par le Studio dans `.agents/skills/` |
| `package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml` | point d'entrée pnpm |
| `.env`, `.env.example` | lus à la racine de chaque worktree |
| `scripts/bridge-watch.ps1` et les `.bridge-*` | le script prend le dossier parent de `scripts/` comme racine |
| `project/` | chemin canonique ; le Rust cherche `<racine>/project` avec `AGENTS.md` et `Index.md` |
| `medias/` | calculé comme voisin de `project/` |
| `memory/`, `templates-hub/` | cités par les consignes, les skills et le Rust |

**Correction :** `.openai/` n'est pas une configuration d'agent. Il contient seulement `hosting.json`, lu par `vite.config.ts` pour héberger le site. Il suit donc le site.

### 4.2 Le reste

- **`docs/`** : documents du dépôt entier. Les documents du logiciel restent dans `backend/desktop/docs/`. Les autres avis d'architecture sont déjà dans `native/track-content-desktop/docs/architecture-review/` : mieux vaut choisir un seul emplacement.
- **`design/`** : ne pas le déplacer. 720 liens de la documentation du Desktop pointent dessus.
- **`tests/`** : 62 fichiers testent `tools/` seul, 52 le site seul, 13 touchent le Desktop, 29 sont mixtes. Laisser à la racine, puis retirer ceux du site avec lui.
- **`public/`** : le Desktop et son paquet utilisent `public/demos/`. À déplacer vers `backend/desktop/resources/demos/` avant d'archiver le reste.
- **Médias et caches** : rester ignorés, sans les regrouper dans un `var/`. Le gain est visuel, et chaque dossier a des appelants.

---

## 5. Chemins à risque

665 fichiers suivis citent `native/track-content-desktop`. La plupart sont de l'historique (331 dans les docs du Desktop, 209 dans `memory/`). **82 fichiers de code et de configuration** sont à traiter, plus 19 consignes et skills actifs.

### 5.1 Bloquants

| Zone | Emplacement | Effet si oublié |
|---|---|---|
| **Recherche de la racine** | `crates/tc-core/src/runtime_paths.rs:12-50`, `src/script_bridge.rs:430-471`, `src/sites/media_helpers.rs:898`, `src/worker.rs:942` | scripts, rendus et tâches lourdes introuvables. La même logique existe en quatre exemplaires |
| **Lancement des superviseurs** | `script_bridge.rs:34`, `worker.rs:84` et `:677`, `media_helpers.rs:921` | tâches lourdes impossibles |
| **Runtimes** | `runtime_paths.rs:85-95` | Node, FFmpeg, CEF et moteur de scène introuvables |
| **Compilation avec `tools/`** | `native_script_engine/catalog.rs:15-31`, `editing_studio/tts_catalog.rs:40` | échec de compilation si `tools/` bouge |
| **Gouvernance des outils** | `agent_registry/tool_governance.rs` | tests Rust en échec |
| **`.gitignore`** | 12 règles `/native/track-content-desktop/…` et `/tools/whisper/` | `runtime/` (2,4 Go) n'est ignoré **que** par le fichier racine : vérifié, `backend/desktop/runtime` ne le serait pas. Un `git add -A` l'ajouterait |
| **Paquet d'installation** | `Build-DesktopPackage.ps1` (46 mentions), `test-runtime-package.ps1` (9) | paquet incomplet |
| **CI** | `.github/workflows/ci.yml` (8 mentions) | le filtre `rust` ne se déclenche plus : la CI semble verte **sans rien tester** |

### 5.2 Pont Drive

`scripts/bridge-watch.ps1` contient 18 mentions : `:27-29`, `:76`, `:88-99`, `:337`, `:488`, `:1346`, `:1630`, `:1683`.
- Un lot préparé par l'agent cloud avant le déplacement utilisera les anciens chemins. Soit il sera refusé, soit il recréera un dossier `native/` fantôme si l'ancien préfixe est encore autorisé.
- Les sauvegardes de `.bridge-backups/` gardent les anciens chemins : `bridge-rollback.ps1` ne doit plus servir pour un lot antérieur au déplacement.
- Le script cite aussi `scripts/setup-bridge.ps1` et `renderer-runtime/`, qui n'existent pas.
- À mettre à jour en même temps : `repomix.config.json`, `.repomixignore`, `.bridge-scope.txt` et les règles publiées dans `05_context/`.

### 5.3 Hors du dépôt

| Élément | Effet |
|---|---|
| Raccourci du menu Démarrer | pointe vers `native\…\target\agent-updates\3d10ae52…\track-content-desktop.exe` : cassé dès le déplacement |
| `latest.json` et `bundle.json` de cette version | chemins absolus ; l'ancien exécutable refusera de démarrer ses scripts, car il cherche `native/track-content-desktop/script-bridge.mjs` |
| `WHISPER_MODEL_PATH`, `WHISPER_CPP_BIN` | cassées si `models/` ou `tools/whisper/` bougent |
| Historique des exécutions | 811 reçus JSON sur 2 139 citent le chemin du dépôt. Historique : ne pas réécrire |
| Processus actifs | un `node.exe` HyperFrames (PID 31440, lancé le 15 décembre) tourne depuis `native/…/runtime/`, et le pont est actif (PID 57484). Windows peut refuser de renommer un dossier utilisé |

### 5.4 Scripts et UI

- 53 modules de `tools/` calculent un chemin parent, souvent la racine avec `../`. Tous sont à relire si `tools/` descend d'un niveau.
- 72 usages de `process.cwd()` : ils fonctionnent seulement si la commande part de la racine. Ne jamais lancer ces scripts depuis `backend/`.
- 11 modules de `tools/` importent `../app/…`.
- `package.json` : 86 lignes citent `tools/`, 5 citent `native/`.
- Svelte : très peu de chemins. `TabTemplate.svelte:168` et `:431` affichent une commande `node tools/…` à copier ; `SettingsAgentHealthCard.svelte` cite le chemin du Desktop.
- `vite.config.ts` ignore `**/native/**` : si le site est conservé, il surveillerait alors `backend/desktop/target` (34 Go). Ajouter `**/backend/**`.
- Les hooks de `.agents/hooks/` cherchent `tools/<script>` n'importe où dans la commande : ils fonctionneraient encore avec `backend/tools/`.

### 5.5 Documentation

Sur 3 183 liens relatifs dans les fichiers Markdown, **1 103 sont déjà cassés**. Ne pas chercher à corriger l'historique : les rapports datés décrivent l'état de leur date. Corriger seulement les 19 consignes et skills actifs, puis ajouter une note de correspondance « ancien chemin → nouveau chemin » dans `memory/index.md`.

---

## 6. Variantes et plan d'exécution

### 6.1 Variantes comparées

| Variante | Pour | Contre | Avis |
|---|---|---|---|
| **A. `backend/desktop` + `frontend/desktop-ui`** | répond à la demande, garde la profondeur | 82 fichiers à traiter | **recommandée** |
| B. `backend/` = racine du crate | un niveau de moins | casse toutes les remontées `../..` | non |
| C. `apps/desktop`, `apps/web`, `packages/` | convention courante des dépôts JavaScript | peu adaptée à un logiciel surtout Rust, sépare moins bien UI et moteur | non |
| D. Nettoyer la racine sans déplacer le Desktop | presque tout le gain visuel, risque faible | pas de `backend/` ni `frontend/` | **bon point d'arrêt** si le planning est chargé |

### 6.2 Lots

Règle commune : un lot par série de commits, arbre propre au départ, aucun autre chantier ouvert, gate verte avant de passer au suivant.

**Lot 0. Base saine**
- Corriger ou retirer les 6 tests en échec. Déclarer `tsx` dans `package.json`.
- `git worktree prune`, puis étiquette Git `pre-reorg`.
- *Contrôle :* `pnpm run check:web` et gate du Desktop vertes.

**Lot 1. Nettoyage**
- Section 2.7 A et B, après ton accord sur la liste exacte.
- *Contrôle :* `pnpm run scripts:doctor`, `pnpm test`.

**Lot 2. Décision sur le site**
- Aligner `project/AGENTS.md`, la règle 02 et l'audit du registre sur la création native, sans D1.
- Extraire vers `backend/domain/` les fichiers utilisés par `tools/`, avec leurs 11 modules appelants, le packager (`app/domain`) et `motion_templates.rs:802`.
- Déplacer `public/demos/`, sauvegarder la base D1, puis archiver le site derrière une étiquette Git.
- *Contrôle :* tests de `tools/`, gate, un rendu de gabarit et une création de projet en aperçu.

**Lot 3. Compatibilité, sans rien déplacer**
- Rust : un seul module donne les chemins du dépôt et remplace les quatre copies de la recherche de racine. Il accepte l'ancienne et la nouvelle arborescence.
- Node : un module équivalent pour `tools/` et `agent-control/`.
- `ui_root()` pour `build.rs`, le serveur local et les tests de parité.
- `.gitignore`, `ci.yml` et `bridge-watch.ps1` acceptent les deux chemins.
- *Contrôle :* gate verte, plus un test Rust pour chaque arborescence.

**Lot 4. Sortie de l'UI vers `frontend/desktop-ui/`**
- `git mv`, puis `pnpm install` dans le nouveau dossier et suppression complète de l'ancien.
- *Contrôle :* gate, tests `desktop:e2e`, et ouverture réelle du logiciel avec une modification visible de l'UI, pour écarter le piège de l'ancien `dist/`.

**Lot 5. Desktop vers `backend/desktop/`**
- Avant : vider la file du pont, l'arrêter, fermer le logiciel et le processus HyperFrames, avec ton accord.
- Un commit de renommage pur, puis un commit de corrections : Git suit mieux l'historique.
- Reconstruire la version agent et réactiver le raccourci. `Use-SourceDesktopShortcut.ps1` refuse une cible inattendue : adapter ses chemins avant.
- Prévoir une recompilation des crates locaux ; les caches de `target/` et de CEF contiennent des chemins absolus.
- *Contrôle :* gate, `git status` sans `runtime/`, CI réellement déclenchée côté Rust, lancement par le menu Démarrer, un lot de test « docs-only » par le pont.

**Lot 6. `tools/` vers `backend/tools/` (facultatif)**
- À faire seulement après quelques jours de stabilité. Touche les 6 inclusions Rust, la gouvernance, le registre, `package.json`, les tests, le paquet, les skills et `WHISPER_CPP_BIN`.
- *Contrôle :* tout ce qui précède, plus la construction du paquet d'installation.

**Lot 7. Retrait de la compatibilité**
- Supprimer l'ancien chemin du lot 3 et mettre à jour consignes et mémoire.

**Retour arrière :** jusqu'au lot 3, un simple `git revert`. Pour les lots 4 à 6, `git revert`, puis réinstaller l'UI, reconstruire la version agent et remettre le raccourci. Ne pas utiliser `bridge-rollback.ps1`.

**Jonction Windows `native/` → `backend/desktop` :** à éviter. Git peut parcourir les deux chemins, et elle masquerait les oublis que l'on cherche.

### 6.3 Décisions qui t'appartiennent

1. **Le site web est-il archivé ?** Ma recommandation : oui, après le lot 2. Sinon, il part en bloc dans `frontend/web/`.
2. **Les fonctions de niches ajoutées au site le 27 décembre** sont-elles déjà couvertes par l'onglet Niches du Desktop ? À confirmer avant l'archivage.
3. **S'arrêter après le lot 2, ou aller jusqu'au lot 5 ?** Je recommande d'aller au lot 5 seulement pendant une période sans chantier parallèle.
4. **`tools/` descend-il dans `backend/` ?** Ma recommandation : plus tard.

---

## 7. Ce qui n'a pas été vérifié

- La suite complète `pnpm test`, la gate et la construction du paquet n'ont pas été lancées : elles écrivent dans le dépôt. Seuls les quatre tests de la section 2.5, `scripts:doctor` et l'audit des consignes ont tourné ; ces deux derniers sont verts.
- L'état actuel de la CI sur GitHub est inconnu : `gh` n'est pas disponible ici.
- Les bases SQLite du Desktop n'ont pas été ouvertes, conformément à la règle 02. Elles peuvent contenir des chemins absolus vers le dépôt. À contrôler par une commande du logiciel avant le lot 5, surtout pour `project/` et `medias/`, même si ces deux dossiers ne bougent pas.
- L'analyse des fichiers « non atteints » lit les imports et les chemins écrits en clair. Un chemin construit à l'exécution lui échappe : relire chaque candidat avant suppression.
