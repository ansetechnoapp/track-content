# LOT-C1-AUDIT-FINAL — 4 Finitions Résiduelles Obligatoires Avant Clôture C1 & Lancement C2

Date : 2026-12-09  
Statut post-réaudit : **4/6 correctifs de `LOT-C1-AUDIT.md` VALIDÉS (`desktop_live` sur `"running"`, parité stricte Live = 33, `runtime_context_from_bridge`, `store.rs` + `suggest.rs` + schémas v1 durcis, 1 299 tests PASS, 0 warning Clippy), MAIS 4 écarts résiduels empêchent encore de déclarer le registre CLI/Skills 100 % exact.**

---

## Garde-fous absolus
- **NE PAS modifier** `Cargo.toml`, `Cargo.lock` ni `resources/ui-v2/`.
- **NE PAS ajouter** de `#[allow(dead_code)]`.
- **Modularité stricte :** chaque fichier sous `src/agent_registry/` doit rester **strictement inférieur à 40 960 octets (< 40 Ko)** (vous pouvez scinder `catalog_cli.rs` et/ou `catalog_cli_studio.rs` en 2 sous-modules si besoin, ex. `catalog_cli_ext.rs` ou `catalog_cli_studio_ext.rs`), `src/agent_cli.rs` < 68 Ko, 0 fichier `.rs` > 200 Ko.

---

## Finition 1 (BLOQUANT) — Corriger les 9 commandes/syntaxes CLI encore erronées dans `catalog_cli.rs`

Chaque ligne ci-dessous a été vérifiée directement contre `src/agent_cli.rs::dispatch()` et échoue aujourd'hui telle qu'écrite dans `catalog_cli.rs` :

| ID actuel dans `catalog_cli.rs` | Erreur constatée | Correction exacte conforme à `src/agent_cli.rs::dispatch()` |
| :--- | :--- | :--- |
| `cli.dossiers.list` | `"dossiers list [offset limit]"` (accepte 0 argument) | `"dossiers list"` |
| `cli.dossiers.preview_create` | `"dossiers preview-create <request.json>"` | `"dossiers preview-create <project-id>"` (exemple : `dossiers preview-create proj_1`) |
| `cli.browser.cdp` | `"browser cdp <request.json>"` (échoue avec argument !) | `"browser cdp"` (sans argument ; exemple : `browser cdp`) |
| `cli.dynamic_text.render` | `"dynamic-text render <request.json>"` (route inexistante !) | **Supprimer** et remplacer par `cli.dynamic_text.validate` (`"dynamic-text validate <request.json>"`) et `cli.dynamic_text.export` (`"dynamic-text export <request.json>"`) |
| `cli.vectorize` | `"vectorize <request.json>"` (route inexistante !) | Remplacer par `cli.vectorize.sources` (`"vectorize sources <project-id>"`) |
| `cli.capcut.audit` | `"capcut audit <request.json>"` | `"capcut audit <project-id>"` |
| `cli.operations.list` | `"operations list"` (route inexistante !) | Remplacer par `cli.operations.list` (`"operations <project-id>"`), `cli.operations.page` (`"operations page <project-id> <offset> <limit>"`) et `cli.operations.show` (`"operations show <project-id> <operation-id>"`) |
| `cli.artifacts.list` | `"artifacts list"` (route inexistante !) | Remplacer par `cli.artifacts.list` (`"artifacts <project-id>"`), `cli.artifacts.page` (`"artifacts page <project-id> <offset> <limit>"`), `cli.artifacts.text` (`"artifacts text <project-id> <artifact-id> [<offset-bytes> <limit-bytes>]"`) et `cli.artifacts.export` (`"artifacts export <project-id> <artifact-id> <absolute-destination>"`) |
| `cli.hyperframes.check` | `"hyperframes check <request.json>"` (route inexistante !) | **Supprimer** et remplacer par `cli.hyperframes.resources` (`"hyperframes resources"`) et `cli.hyperframes.export_reference` (`"hyperframes export-reference <mp4|webm|captions> <absolute-directory>"`) |

---

## Finition 2 (BLOQUANT) — Indexer les ~75 vraies routes CLI encore omises (`by_surface.cli >= 150`)

Actuellement `agent index` n'expose que `88` routes CLI (le test avait été abaissé à `>= 70`) alors que `src/agent_cli.rs::dispatch()` en expose ~158 réelles. Ajouter toutes les vraies routes manquantes ci-dessous (en créant un 3e sous-module ex. `catalog_cli_studio_ext.rs` ou `catalog_cli_tools.rs` afin que chaque fichier reste bien sous 40 Ko) :

### A. Routes hors `editing-studio` manquantes (`catalog_cli.rs` / `catalog_cli_tools.rs`)
- **Sites (8) :** `sites runtime`, `sites open <provider-id>`, `sites preflight <request.json>`, `sites submit <request.json>`, `sites task <request-id>`, `sites pause <request-id>`, `sites resume <request-id>`, `sites cancel <request-id>`.
- **Motion (8) :** `motion catalog`, `motion show <project-id>`, `motion validate <request.json>`, `motion templates catalog`, `motion templates show <project-id>`, `motion templates validate <request.json>`, `motion templates export <request.json>`, `motion templates recipe <request.json>`.
- **Media (3) :** `media search <project-id> <query>`, `media validate <request.json>`, `media save <request.json>`.
- **Captures (5) :** `captures sources <project-id>`, `captures resolve-source <project-id> <media-id>`, `captures list <project-id> <media-id>`, `captures purge <project-id> <media-id> [--confirm]`, `captures preflight <request.json>`.
- **CapCut (2) :** `capcut transitions-plan <request.json>`, `capcut cut-preview <request.json>`.
- **Dossiers & Imports (4) :** `dossiers import-preview <project-path>`, `import-d1-preview <readonly-sqlite-file>`, `import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm`, `browser-export-preview <export.json>`.
- **Google Drive (6) :** `google-drive configure <config.json>`, `google-drive import-oauth-client <client_secret.json>`, `google-drive auth-connect`, `google-drive auth-disconnect`, `google-drive plan <folder-id> [bidirectional|push|pull]`, `google-drive apply <folder-id> <plan-digest> [bidirectional|push|pull] [--conflict-policy skip|copy-conflict|keep-local|keep-remote] --confirm`.
- **Scripts (3) :** `scripts history <project-id>`, `scripts show <project-id> <run-id>`, `scripts cancel <project-id> <run-id>`.
- **Runs (2) :** `run-checks <run-id>`, `task-claim release <run-id> <task-id> <agent-id>`.

### B. Routes `editing-studio` manquantes (`catalog_cli_studio.rs` / `catalog_cli_studio_ext.rs`)
- **Video Review & Corrections (6) :** `editing-studio comments <project-id> <version-id> <offset> <limit>`, `editing-studio corrections list <project-id> <offset> <limit>`, `editing-studio corrections show <project-id> <batch-id>`, `editing-studio corrections next <project-id> --claim <agent-id>`, `editing-studio corrections renew <project-id> <batch-id> <agent-id>`, `editing-studio corrections release <project-id> <batch-id> <agent-id>`.
- **Design Board & Corrections (11) :** `editing-studio design board <project-id>`, `editing-studio design require-approved <project-id>`, `editing-studio design plan <request.json>`, `editing-studio design present <request.json>`, `editing-studio design sync-composition <request.json>`, `editing-studio design comments <project-id> <revision-id> <offset> <limit>`, `editing-studio design events <project-id> <after-event-id> [wait-ms]`, `editing-studio design corrections next <project-id> --claim <agent-id>`, `editing-studio design corrections acknowledge <project-id> <claim-id> <agent-id>`, `editing-studio design corrections renew <project-id> <claim-id> <agent-id>`, `editing-studio design corrections release <project-id> <claim-id> <agent-id>`.
- **Timeline avancée (10) :** `editing-studio timeline sequence <request.json>`, `editing-studio timeline insert-media <request.json>`, `editing-studio timeline import-asset <request.json>`, `editing-studio timeline replace-missing-asset <request.json>`, `editing-studio timeline remove-asset <request.json>`, `editing-studio timeline transfer-track <request.json>`, `editing-studio timeline rename <request.json>`, `editing-studio timeline duplicate <request.json>`, `editing-studio timeline delete <request.json>`, `editing-studio timeline reorder <request.json>`.
- **Skills & Templates (5) :** `editing-studio skills delete <section> <skill-id> [--confirm]` (et corriger l'exemple de `skills.show` en `gemini_tts_voice`), `editing-studio template list`, `editing-studio template show <template-id>`, `editing-studio template apply <request.json>`, `editing-studio template save-custom <request.json>`.
- **Text-Audio (4) :** `editing-studio text-audio review <request.json>`, `editing-studio text-audio proposal show <set-id>`, `editing-studio text-audio retain-proposal <set-id> <proposal-id>`, `editing-studio text-audio discard-proposal <set-id>`.
- **Script-Visuals (6) :** `editing-studio script-visuals capabilities`, `editing-studio script-visuals show <project-id>`, `editing-studio script-visuals undo-transfer <request.json>`, `editing-studio script-visuals resume-transfer <project-id> <operation-id>`, `editing-studio script-visuals cancel-transfer <project-id> <operation-id>`, `editing-studio script-visuals transfer-all <project-id> --track-id <id> [--composition-id <id>] [--confirm]`.

*(Astuce : dans `resolve_cli_command_id`, si une route n'a qu'un seul mot littéral comme `operations <project-id>` ou `artifacts <project-id>`, la règle du préfixe littéral le plus long continuera de choisir d'abord `operations page` / `operations show` / `artifacts page` / `artifacts text` / `artifacts export` avant de retomber sur `operations` / `artifacts`.)*

---

## Finition 3 (HAUT) — Inclure les 5 vrais skills `text_motion` embarqués dans `catalog_scripts.rs`

### Problème constaté
Dans `src/agent_registry/catalog_scripts.rs` :
```rust
let text_motion = catalogs.merge(SkillSection::TextMotion, Vec::new());
```
Passer `Vec::new()` laisse la section `text_motion` vide (**0 skill** au lieu des **5 vrais skills** embarqués dans `resources/editing-studio/skills/` : `audio_expressive_tags`, `framed_card`, `kinetic_word_2d`, `sequenced_list`, `split_screen_title`), d'où `by_surface.skill == 20` au lieu de `25`.

### Correction exacte
1. Vérifier dans `src/editing_studio/skill_catalog.rs` et `src/agent_cli/editing_studio/skills.rs` quelle fonction retourne les skills embarqués `text_motion` (exactement celle appelée par `editing-studio skills list text_motion`) et la passer à `catalogs.merge(SkillSection::TextMotion, ...)` au lieu de `Vec::new()`.
2. Corriger aussi dans `catalog_scripts.rs` la condition `*script_id == "caption-conversion-preflight"` en `*script_id == "capcut.caption-conversion-preflight"` (le vrai `script_id` déclaré dans `tool_catalog.rs`).

---

## Finition 4 (HAUT) — Corriger les 3 références `unblock_with` cassées & verrouiller par test bloquant

### Problème constaté
Trois entrées pointent encore dans `unblock_with` vers des `command_id` supprimés :
1. `catalog_live.rs` (`live.studio_render_control`) : `"cli.editing_studio.render"` -> remplacer par `"cli.editing_studio.timeline.show"`.
2. `catalog_live.rs` (`live.studio_capcut_control`) : `"cli.capcut.status"` -> remplacer par `"cli.capcut.audit"`.
3. `catalog_scripts.rs` (helpers `agent-control.mjs`) : `"cli.browser.status"` -> remplacer par `"cli.browser.cdp"`.

### Nouveaux tests bloquants à ajouter dans `src/agent_registry/tests.rs`
1. **`registry_cross_references_resolve`** : vérifie que **100 %** des identifiants dans `item.unblock_with` et `item.typical_next` de chaque entrée du registre existent dans `find_by_id(id).is_some()` (zéro référence pendante possible).
2. **`cli_catalog_has_no_invented_roots_and_covers_core_families`** :
   - Ajouter à `forbidden` les 9 formes erronées corrigées en Finition 1 (`"dossiers list ["`, `"dossiers preview-create <request"`, `"browser cdp <"`, `"dynamic-text render"`, `"vectorize <"`, `"capcut audit <request"`, `"operations list"`, `"artifacts list"`, `"hyperframes check"`).
   - Remonter l'assertion de couverture à **`assert!(cli_items.len() >= 150, ...)`**.
3. **`registry_aggregates_real_studio_skills_across_four_sections`** :
   - Vérifier **`skills.len() >= 25`** et que chacune des 4 sections (`"skill.text_motion."`, `"skill.video_montage."`, `"skill.audio."`, `"skill.visual_research."`) compte au moins 4 entrées.

---

## Portes de revalidation finale (séquentielles — TOUTES à code retour 0)

Exécuter et consigner dans **`## 7. Validation finale Lot C1`** de `native/track-content-desktop/docs/agent-control-evolution/LOT-C1-REPORT.md` :
1. `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/` intouchés (`git status --short`).
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0**.
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **code 0 (0 warning, 0 `#[allow(dead_code)]`)**.
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0**.
5. Smoke test `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent index` -> vérifier **`counts.total >= 255`**, **`by_surface.cli >= 150`**, **`by_surface.live == 33`** (`wired_live == 17`, `unwired_live == 16`), **`by_surface.script == 51`**, **`by_surface.skill >= 25`**.
6. Tailles exactes en octets : tous les fichiers `src/agent_registry/*.rs` strictement **< 40 960 octets**, `src/agent_cli.rs` **< 68 Ko**.
