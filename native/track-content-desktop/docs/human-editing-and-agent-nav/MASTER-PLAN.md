# Plan Directeur — Édition Humaine Sans Friction, Synchro Aperçu ↔ Timeline & Navigation Agent « Just-in-Time » (Lots 0 → 3)

- **Date :** 2026-12-24
- **Base dépôt vérifiée :** `main` @ `d72540a0` (post `LS4-A/A.1/B/C` + `56ec482a` E2E 31/31)
- **Références d'arbitrage clôturées :**
  - `docs/architecture-review/HUMAN-EDITING-AND-AGENT-NAV-CLOUD-BRIEF.md`
  - `docs/architecture-review/HUMAN-EDITING-AND-AGENT-NAV-LOCAL-OPINION.md`
- **Protocole d'exécution imposé par l'utilisateur :** **PHASE A (100 % CODE-ONLY SUR TOUS LES LOTS 0 → 3 + 6 TESTS E2E)** suivie d'une **PHASE B (PASSE UNIQUE DE VALIDATION FINALE)**.

---

## 0. Règle Absolue d'Exécution (Code-Only First -> Passe Unique)

1. **PHASE A — Écriture intégrale de tout le code (INTERDICTION ABSOLUE de lancer `pnpm`, `cargo`, `clippy`, `test`, `build`, `Invoke-MaintenanceGate.ps1` ou `desktop:e2e` entre les lots) :**
   - Implémenter séquentiellement dans cet ordre exact :
     1. `LOT-0-SPEC.md` (Pré-vol terrain, unification `Ctrl+Z`, 7 correctifs live/drag, diagnostic & correctif CEF OSR code 2, hygiène Git `.gitignore`)
     2. `LOT-1-SPEC.md` (Synchro bidirectionnelle Aperçu ↔ Timeline, 1-clic `LiveScene` & Z-order natifs, `mp4_dirty` + 2 iframes, `get_composition` + garde `revision` + `write_guard.rs` 11 modules + Popover `⚡ Activité`, capture single-frame CDP sur *dirty*)
     3. `LOT-2-SPEC.md` (Navigation Agent « Just-in-Time » : 6 routeurs `tc-domain-*` + `references/<id>.md`, *Slice-First* `timeline show` & `agent schema show`, fix `motion capabilities` + 9 cartes LiveScene dans `agent_registry` + `agent resolve --task`)
     4. `LOT-3-SPEC.md` (`PreviewFloatingContextBar.svelte`, ticket `✦ Retoucher` sur `editing_studio_corrections`, survie/réconciliation `humanOverrides` + fix race 50 s `craft-update`, verrou `UNEDITABLE_CUSTOM_HTML` / `DUPLICATE_TC_ID` + fallback `auto_node_<idx>`)
     5. Écriture des **6 nouveaux scénarios E2E** dans `native/track-content-desktop/tests/ui-v2-studio.e2e.mjs` (détaillés dans `FINAL-VERIFICATION-CHECKLIST.md` §1) ainsi que des tests unitaires Rust requis par les Lots 0 à 3.
2. **PHASE B — Passe Unique de Validation & Corrections Progressives (`FINAL-VERIFICATION-CHECKLIST.md`) :**
   - **UNIQUEMENT** une fois 100 % du code des Lots 0, 1, 2, 3 et des tests écrit, fermer toute instance de `track-content-desktop.exe` puis dérouler `FINAL-VERIFICATION-CHECKLIST.md` dans l'ordre exact, corriger d'un bloc les éventuelles erreurs remontées, produire le binaire `release` à jour et rédiger le rapport final consolidé `docs/human-editing-and-agent-nav/ALL-LOTS-FINAL-REPORT.md`.

---

## 1. Vue d'Ensemble des 4 Lots

| Lot | Spécification | Objectif métier mesurable | Impact clé |
| :---: | :--- | :--- | :--- |
| **Lot 0** | `LOT-0-SPEC.md` | Unifier `Ctrl+Z` / `Ctrl+Y` / `Space` sur `LiveScene`, corriger les 7 bugs `agentControlHandler` / `PointerCancel` / `DiffBar`, résoudre le crash CEF OSR (code 2) à l'export final, nettoyer les 3 dumps QA committés dans `d72540a0`. | Débloque à 100 % le test terrain LS4 et l'export MP4 final. |
| **Lot 1** | `LOT-1-SPEC.md` | Synchro Aperçu ↔ Timeline instantanée (`SelectionTarget`, survol 0 RPC / 0 recalcul `canvasTracks`, `revealClipInTimeline` X/Y + halo + `F`), 1-clic `LiveScene` sans masquer les calques natifs supérieurs, `Alt+Clic` (> 3 px pan) + menu Z-order, lecture hybride `mp4_dirty` + 2 iframes, `get_composition` + garde `revision` + `write_guard.rs` (11 modules CLI) + popover `⚡ Activité`, capture single-frame CDP (~0,6 s) des clips *dirty*. | Manipulation fluide 60 fps + zéro perte de repère entre Aperçu, Timeline et Agent. |
| **Lot 2** | `LOT-2-SPEC.md` | Condenser `.agents/skills/` en 6 routeurs `tc-domain-*` + `references/<id>.md` (−84 % frontmatter permanent), ajouter `--summary` / `--window-sec` / `--track` / `--clip` sur `timeline show` (−99 %) et `--action` / `--pointer` sur `agent schema show`, corriger `motion capabilities`, indexer les 9 cartes `LiveScene` dans `agent_registry` et ajouter `agent resolve --task` (`<= 4 Ko`). | Fin de la surcharge contexte agent ; accélération massive pour le montage long-format. |
| **Lot 3** | `LOT-3-SPEC.md` | Mini-barre flottante contextuelle sur l'aperçu (`PreviewFloatingContextBar.svelte`), pont `✦ Retoucher` branché sur `editing_studio_corrections` + `latest-targeted-edit.json` + presse-papiers + PNG local, fix race 50 s de `craft-update` + survie/migration `PreserveHuman` des `humanOverrides`, et verrou `UNEDITABLE_CUSTOM_HTML` / `DUPLICATE_TC_ID` sur `custom_html` + fallback `auto_node_<idx>`. | Expérience Canva × Figma × DaVinci avec délégation chirurgicale à l'agent et zéro boîte noire. |

---

## 2. Fichiers Strictement Protégés & Invariants Non Négociables

### 2.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` et `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`
- `native/track-content-desktop/src/storage/mod.rs` (ne rien y grossir ; aucune nouvelle table nécessaire)
- `native/track-content-desktop/src/editing_studio/composition.rs` (152,9 Ko) et `timeline_edit.rs` (136,8 Ko)
- `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte` (44 816 o)
- Données de production du pilote `project/00000020/**` et `medias/00000020/01_sources/**` (seul `git rm --cached` des 3 dumps `medias/00000020/qa/*.json` est autorisé, sans supprimer de source utile).

### 2.2 Invariants Techniques Bloquants (Tous Lots)
1. **Modularité stricte :**
   - **0 fichier Rust > 200 Ko** (`204 800 o`).
   - **0 fichier UI v2 > 45 Ko** (`46 080 o`) : extraire `motionCraftModel.ts` hors de `motionCraftLive.svelte.ts` (44 970 o → ~38 600 o) **avant** tout ajout dans `motionCraftLive.svelte.ts` ; garder `StudioPreviewStage.svelte` (< 42 Ko), `studio.svelte.ts` (< 36 Ko), `PreviewHeaderBar.svelte` (< 24 Ko).
2. **Hygiène Rust & UI v2 :**
   - **0 `#[allow(dead_code)]`** ajouté.
   - **0 `std::process::Command::new`** brut (`tests/no_unprotected_commands.rs` 100 % PASS ; toujours utiliser `crate::system_command::background_command`).
   - **100 % variables CSS `tokens.css`** (thèmes Sombre & Clair ; aucune couleur hex/rgba codée en dur dans les nouveaux composants).
   - **Convention anti-boucle Pont Rust (`handlers.rs`) :** toute nouvelle méthode RPC de lecture retournant une `composition` doit se terminer par `.state` (pour ne jamais diffuser `studio.composition.updated` en boucle).
   - **Parité SSOT & Schémas :** tout nouveau schéma `*.schema.json` sous `schemas/` doit être déclaré dans `src/agent_cli/schemas.rs::SCHEMAS` ; toute nouvelle route RPC métier doit être mappée dans `src/agent_registry/` (`parity_contract_tests` 100 % PASS, **0 exception ajoutée** à `ALLOWED_UNMAPPED_RPCS`).
   - **Performance Svelte 5 :** `hoveredTarget` ne doit **jamais** être lu dans `projectMontageToCanvasTracks` (`TimelineTracksArea.svelte`) ni émettre aucun appel RPC ; isoler sous `untrack(...)` tout `$effect` qui écrit un état voisin.

### 2.3 Cinq Anti-Priorités Verrouillées (NE PAS CODER)
1. **Pas de patchs JSON différentiels sur `/api/internal/notify`** (`get_composition` unitaire + garde monotone `next.revision < prev.revision` suffisent).
2. **Pas de façade/serveur MCP** dans ce programme (reporté après clôture EP01).
3. **Pas d'indexation des 261 Ko de `motion-template-catalog.v1.json`** dans `agent_registry` (`template_macro.rs` reste gelé).
4. **Pas de salon de chat LLM parallèle dans l'aperçu** (réutiliser `editing_studio_corrections` + fichier inbox projet + presse-papiers).
5. **Pas de découpage massif de `composition.rs` ou `timeline_edit.rs`**.
