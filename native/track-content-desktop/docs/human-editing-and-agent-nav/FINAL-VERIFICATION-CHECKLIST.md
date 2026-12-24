# FINAL-VERIFICATION-CHECKLIST — Passe Unique de Validation Globale (Lots 0 → 3)

> **RÈGLE ABSOLUE :** n'exécuter cette checklist qu'**UNE SEULE FOIS**, uniquement après que **100 % du code des Lots 0, 1, 2 et 3** + les **6 nouveaux scénarios E2E** ci-dessous sont entièrement écrits.

---

## 1. Les 6 Nouveaux Scénarios E2E à Écrire en Fin de Phase A (`native/track-content-desktop/tests/ui-v2-studio.e2e.mjs`)

Ajouter ces 6 scénarios au-dessus des 31 scénarios existants (objectif final : **37/37 PASS**) :
1. **`e2e-ls-undo-unified` :** sélectionner un clip `LiveScene`, déplacer un élément `[data-tc-id]` dans l'iframe, envoyer `Ctrl+Z` **sans quitter le focus de l'iframe** → vérifier que la position revient à l'origine et que `Composition.revision` progresse proprement ; puis cliquer la timeline en vue `Montage vidéo` et envoyer `Ctrl+Y` → vérifier que la retouche est rétablie.
2. **`e2e-ls-zorder-native-above` :** poser une `LiveScene` sur Piste 1 et un `TextClip` natif sur Piste 2 au même timecode ; sélectionner la `LiveScene` (iframe interactive montée), puis cliquer le `TextClip` dans l'aperçu → vérifier que `studio.selectedClipId` bascule bien sur le `TextClip` (non occulté par l'iframe).
3. **`e2e-reveal-in-timeline-xy` :** créer 10 pistes et un clip à `45 s` sur la piste 9 (hors champ X et Y au scroll `(0, 0)`), déclencher la sélection depuis l'aperçu / `studio_timeline` → vérifier que `.tl-tracks-scroll.scrollTop > 0` et `.scrollLeft > 0` ramènent le clip dans le viewport.
4. **`e2e-agent-control-7-fixes` :** sur une composition à `24 fps`, envoyer `selected_clip_ids: [c1, c2]`, `step_frames: 24`, `studio_panels: { composition_panel: 'effects' }` et `studio_skills_control: { action: 'open_guide', skill_id: '...' }` → vérifier `selectedClipIds.length === 2`, `playheadSec === 1.0`, l'ouverture de `'Effets'` puis `'Skills'` (non vide) et de la modale guide.
5. **`e2e-revision-monotonic-and-pointercancel` :** déclencher `pointercancel` pendant un drag sur `TimelineCanvasSurface`, pousser une mise à jour CLI (`rev N+1`), puis injecter une réponse retardée (`rev N`) → vérifier que `rev N+1` s'affiche immédiatement (drag non bloqué) et n'est jamais écrasée par `rev N`.
6. **`e2e-hover-zero-rpc` :** balayer la souris sur 15 clips de la timeline et de l'aperçu pendant 2 s en écoutant les trames WebSocket sortantes → vérifier **`0` appel RPC** émis par le survol bidirectionnel.

---

## 2. Séquence Unique de Validation Finale (Phase B — Ordre Strict)

**Prérequis :** fermer toute instance en cours de `track-content-desktop.exe` avant de démarrer les builds.

1. **Contrôle statique & hygiène :**
   - Vérifier que **0 fichier protégé** de `MASTER-PLAN.md §2.1` n'a été modifié.
   - Vérifier `0 #[allow(dead_code)]` ajouté, `0 std::process::Command::new` brut, `100 % tokens.css` sur les nouveaux composants.
   - Vérifier les plafonds exacts en octets (`0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`, `motionCraftLive.svelte.ts < 42 000 o`).
   - Nettoyer Git & poste : `git rm --cached` sur les 3 dumps `medias/00000020/qa/*.json` committés dans `d72540a0` (si encore indexés) et purger `%TEMP%\tc-ui-v2-capture-f4HEB2`.
2. **UI v2 (`pnpm`) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**.
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → `dist/index.html` régénéré.
3. **Rust Clippy & Tests :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → **0 warning**.
   - Suites ciblées (`tc-studio`, `tc-agent-cli`, `tc-core`, binaire : `motion_craft`, `preview_capture`, `skills_export`, `agent_registry`, `schemas`, `parity_contract_tests`, `no_unprotected_commands`, `workspace_leases`, `render_controller`).
   - **Une seule passe** de `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **6/6 PASS (`FAIL: 0`, `WARN: 0`)**.
4. **Builds binaires (debug + release débridé 100 % CPU) :**
   - Build `debug` (`cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`).
   - Build `release` rapide débridé (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_INCREMENTAL=1`) → `target/release/track-content-desktop.exe` à jour.
5. **Synchronisation `.agents/skills/` & Smoke Tests CLI réels (sur le binaire compilé) :**
   - `editing-studio skills sync-agent-standard` → vérifier **6 routeurs `tc-domain-*` + 39 `references/<id>.md`**, 0 doublon sans `tc-`, frontmatter YAML total réduit d'environ −84 %.
   - `editing-studio timeline show <project> <comp> --summary` → vérifier sortie compacte (`~3–5 Ko`).
   - `agent schema show desktop-command.v1 --action studio_timeline` → vérifier sous-schéma tranché (`< 4 Ko`).
   - `agent resolve --task "retoucher un titre animé sur le hook" --project-id 00000020` → vérifier sortie JSON valide `<= 4 096 octets`.
   - `editing-studio motion capabilities` → vérifier l'absence de `code_motion` comme exemple recommandé.
   - Essai réel d'export MP4 final (vérifiant la disparition du crash CEF OSR code 2 du Lot 0) + essai `preview capture --contact-sheet` sur un clip `LiveScene` *dirty* (`live_rasterized_clip_ids` non vide).
6. **Suites Navigateur & E2E UI v2 :**
   - `node native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs` → **100 % PASS**.
   - `pnpm run desktop:e2e` → **37/37 PASS** (31 historiques + 6 nouveaux).
7. **Rapport Final Consolidé & Commit(s) Propres :**
   - Rédiger `native/track-content-desktop/docs/human-editing-and-agent-nav/ALL-LOTS-FINAL-REPORT.md` détaillant pour chaque lot (0 → 3) : fichiers créés/modifiés avec tailles exactes en octets, cause racine et correctif du crash CEF OSR code 2, résultats exacts de toutes les portes (Phase B), mesure avant/après du frontmatter `.agents/skills/` et de `timeline show --summary`, et éventuelles réserves.
   - Faire un commit Git propre (ou commits propres par lot) sur `main` sans embarquer aucun dump QA ni fichier hors périmètre.
