# LOT-C2-AUDIT-FINAL — 3 Finitions Bloquantes avant Validation Définitive C2

Date : 2026-12-09  
Périmètre vérifié : `LOT-C2-REPORT.md` (§4), `studio_silence.rs`, `inspect.rs` (28 206 o), `inspect_heartbeat.rs`, `inspect_tests.rs`, `parity_contract_tests.rs`, `agent_registry/{mod,tests}.rs`, `uiStateSync.svelte.ts` (5 832 o), `App.svelte`.  
Verdict : Les correctifs 1, 2, 4 (budget `< 30 Ko` + tests préconditions) et 5 (`uiStateSync.svelte.ts`) sont bons, **mais la relecture ligne par ligne a attrapé 1 régression critique dans `App.svelte` et 2 écarts fonctionnels dans `agent_registry/mod.rs` / `inspect.rs`**.

Appliquer **exactement ces 3 finitions**, puis exécuter les portes de la Section 4 jusqu'au **code retour 0**.

---

## Finition 1 (CRITIQUE — Raccourcis clavier & garde zoom rendus inatteignables) — `resources/ui-v2/src/App.svelte`

### Bug constaté dans `App.svelte`
Dans `onMount(() => { ... })`, un `return` anticipé a été inséré juste après `studio.init();` :
```ts
onMount(() => {
  app.init();
  studio.init();
  return () => {
    disposeUiStateSync();
  };

  const onKeydown = (event: KeyboardEvent) => { ... }; // <-- CODE MORT INATTEIGNABLE !
  ...
  window.addEventListener('keydown', onKeydown);
  window.addEventListener('wheel', onWindowWheel, { passive: false });
  return () => {
    codeArtefacts.cancelPrefetch();
    window.removeEventListener('keydown', onKeydown);
    window.removeEventListener('wheel', onWindowWheel);
  };
});
```
Conséquence : `Ctrl+K`, `Ctrl+J`, `Escape`, `Ctrl+Maj+1..5`, `Ctrl+Maj+B`, le blocage `Ctrl+molette` et `codeArtefacts.cancelPrefetch()` ne sont plus jamais enregistrés !

### Correction exacte
1. Supprimer les 3 lignes du `return () => { disposeUiStateSync(); };` prématuré juste après `studio.init();`.
2. Appeler `disposeUiStateSync();` dans l'unique `return () => { ... }` à la fin de `onMount` :
```ts
  return () => {
    disposeUiStateSync();
    codeArtefacts.cancelPrefetch();
    window.removeEventListener('keydown', onKeydown);
    window.removeEventListener('wheel', onWindowWheel);
  };
```

---

## Finition 2 (BLOQUANT — `active_composition_id` écrasé par `list.first()`) — `src/agent_registry/mod.rs`

### Bug constaté
`runtime_context_from_bridge()` remplit bien `ctx.active_composition_id = live_comp_id` depuis `ui_live_state`, mais appelle immédiatement `enrich_context_with_composition(&mut ctx)` qui fait :
```rust
if let Some(primary) = list.first() {
    ctx.active_composition_id = Some(primary.composition_id.clone());
    ctx.active_composition_revision = Some(primary.revision.to_string());
}
```
Si l'utilisateur ou l'agent travaille sur une chronologie secondaire, `RuntimeContext` l'écrase par la première composition et renvoie la mauvaise `active_composition_revision`.

### Correction exacte
Dans `enrich_context_with_composition(ctx: &mut RuntimeContext)` (`src/agent_registry/mod.rs`) :
```rust
fn enrich_context_with_composition(ctx: &mut RuntimeContext) {
    if let Some(ref pid) = ctx.active_project_id
        && let Ok(studio) = crate::editing_studio::StudioStore::open()
        && let Ok(list) = studio.list_compositions(pid)
    {
        ctx.has_composition = !list.is_empty();
        let selected = ctx
            .active_composition_id
            .as_deref()
            .and_then(|cid| list.iter().find(|c| c.composition_id == cid))
            .or_else(|| list.first());
        if let Some(comp) = selected {
            ctx.active_composition_id = Some(comp.composition_id.clone());
            ctx.active_composition_revision = Some(comp.revision.to_string());
        }
    }
}
```

---

## Finition 3 (HAUT — Vrais compteurs `studio.skills`, `capcut_caption`, `audio`, `scripts` & `window.shell_preferences`) — `src/ui_bridge/inspect.rs`

### Problèmes constatés
1. **`studio.skills` renvoie `0` sur les 4 sections :** `serde_json::to_value(load_skill_catalogs())` ne lit pas les skills embarqués. Il faut fusionner comme dans `catalog_scripts.rs` :
   ```rust
   use crate::editing_studio::{
       SkillSection, audio_skills_catalog, load_skill_catalogs, motion_skills_catalog,
       video_montage_skills_catalog, visual_research_skills_catalog,
   };
   ```
   et compter `catalogs.merge(SkillSection::TextMotion, motion_skills_catalog()).len()`, idem pour `VideoMontage`, `Audio` et `VisualResearch`.
2. **`studio.capcut_caption` :** inclure `linked_draft_id` (depuis `session.active_draft_id` / registre projet), `link_status`, `capcut_title` et `text_clip_count`.
3. **Domaines `audio`, `scripts` & `window.shell_preferences` (live + headless) :**
   - Dans `audio` (live ET headless quand `options.has_domain("audio")`) : exposer `native_audio`, `buses_count`, `audio_clips_count` (depuis la composition active) et `project_results_count` (via `load_project_audio_results(pid).map(|v| v.len()).unwrap_or(0)`).
   - Dans `scripts` (live ET headless quand `options.has_domain("scripts")`) : exposer `script_bridge_started` (`false` en headless) et, si `options.is_full()`, `recent_runs_count` (lecture pure Rust des fichiers JSON dans `<desktop_data>/agent-script-runs/`, sans jamais démarrer Node.js).
   - Dans `window.shell_preferences` : fusionner les réglages SQLite (`appearance`, `density`, `browser_restore_tabs`, `editing_studio_compact_layout`) avec les champs live de `ui_live.shell_preferences`.
4. **Budget strict :** `src/ui_bridge/inspect.rs` doit rester **strictement < 30 720 octets** (déporter des helpers de blocs dans `src/ui_bridge/inspect_heartbeat.rs` ou `src/ui_bridge/inspect_domains.rs` si nécessaire pour garder `inspect.rs` ≤ 29 500 o).

---

## 4. Portes Finales Séquentielles Obligatoires (TOUTES à code retour 0)

1. Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` sont intouchés.
2. Vérifier les tailles exactes : `src/ui_bridge/inspect.rs` **< 30 720 o**, `resources/ui-v2/src/lib/uiStateSync.svelte.ts` **< 6 144 o**, `src/agent_cli.rs` **< 69 632 o**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (0 error)**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré avec `App.svelte` corrigé)**.
5. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
6. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]`)**.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**.
8. Smoke test CLI : `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact desktop inspect --depth full` → vérifier dans la sortie que `studio.skills.text_motion >= 4`, `studio.skills.video_montage >= 4`, `studio.skills.audio >= 4`, `studio.skills.visual_research >= 4`, et que `audio` + `scripts` sont présents.
9. Ajouter `## 5. Validation finale Lot C2` dans `native/track-content-desktop/docs/agent-control-evolution/LOT-C2-REPORT.md` avec les tailles exactes et les résultats des portes ci-dessus.
