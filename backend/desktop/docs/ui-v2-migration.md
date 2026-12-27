# Migration UI v2 — Clôturée (remplacée par UI v2 unique & Agent-First)

> **Statut : CLÔTURÉ (8 décembre 2026).**  
> La phase de migration parallèle `egui` <-> `--ui=v2` et la règle de parité stricte 1:1 avec `egui` sont **terminées et levées**.  
> **UI v2** (`wry` WebView2 + Svelte 5 + TypeScript + Vite) est désormais **l'unique interface graphique** de Track Content Desktop (lancée par défaut sans flag). Le code `egui` (`src/app/`, `--ui=egui`, `--gui-snapshot`) est définitivement supprimé.  
> **Suite officielle :** [docs/agent-first-evolution/MASTER-PLAN.md](agent-first-evolution/MASTER-PLAN.md) et [memory/agents/07-logiciel-de-bureau.md](../../../memory/agents/07-logiciel-de-bureau.md).

## Lancement actuel
- **Lancement par défaut (UI v2 unique, sans flag) :**
```powershell
cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
```
- **Mode développement frontend avec `pnpm` (obligatoire après toute édition de `resources/ui-v2/src/`) :**
```powershell
pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build
```

## Point d'archive historique (`egui`)
- **Branche de sauvegarde Git :** `backup/pre-ui-v2-egui-2026-12-03` (commit `5872253b`) — conservée uniquement comme archive Git historique.

---

## Journal historique des 10 vues Studio (figé à la clôture)
- [ ] **1A. Montage vidéo — Géométrie 3 colonnes, Panneau gauche 6 panneaux + Bibliothèque conditionnelle & Lecteur central** *(sources Svelte 5/TS/CSS et pont Rust livrés dans `tc_v1.2.0` ; exécuter `pnpm check && pnpm build` puis contrôle comparatif live côte à côte `egui` ↔ `--ui=v2`)*
- [ ] **1B. Montage vidéo — Inspecteur droit complet, Timeline multipiste avancée & Menus contextuels** *(onglets de domaine de l'inspecteur, images-clés/courbes Bézier, HUD Zone de travail + modale marqueurs, barre `À PARTAGER`, menu clip CapCut 8 groupes, duplication/transfert de pistes et raccourcis clavier livrés dans `tc_v1.2.0` ; contrôle comparatif live à valider)*
- [ ] 2. **Comparaison** (`editing_studio_comparison_ui.rs`)
- [ ] 3. **Timeline** (`editing_studio_composition_ui.rs` + `editing_studio_timeline_chassis.rs`)
- [ ] 4. **Texte** (`editing_studio_text_audio_ui.rs`)
- [ ] 5. **Audio** (`editing_studio_audio_ui.rs` + 13 sous-modules)
- [ ] 6. **Visuels** (`editing_studio_script_visuals_ui.rs` + 10 sous-modules)
- [ ] 7. **Rythme** (`rhythm_ui`, `broll_ui`, `recap_ui`, `sequencer_ui`, `ab_ui`)
- [ ] 8. **Code & Artefacts** (`editing_studio_code_artefacts_ui.rs`) — écran Svelte, store et RPC `studio.code_artefacts.*` implémentés; `pnpm check`, `pnpm build` et `cargo check` passent. Porte de parité visuelle live encore ouverte : `agent-control status` ne trouve aucune session Desktop.
- [ ] 9. **Frame sélectionnée** (`editing_studio_design_ui.rs` + `design_timeline_ui.rs` + `timeline_images_ui.rs`)
- [ ] 10. **Lecteur vidéo** (`editing_studio_render_ui.rs`)
