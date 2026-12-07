# Migration UI v2 — Architecture Hybride Rust + WebView2 (Svelte 5)

## Règle absolue (non transgressible) — Parité stricte 1:1 avec `egui`
Autorité canonique : [memory/agents/07-logiciel-de-bureau.md](../../../memory/agents/07-logiciel-de-bureau.md#migration-ui-v2---ui-v2--règle-absolue-de-parité-stricte-11-avec-egui--4-décembre-2026).

Cette migration n’est **jamais** une refonte de zéro ni une redécision des dispositions, emplacements ou fonctionnalités existantes. Elle corrige **uniquement** les trois limites de rendu d’`egui` (typographie DirectWrite/ClearType, physique d’interaction douce avec ombres multi-couches, et finition visuelle à îlots arrondis / gouttières nettes sans bordures 1 px omniprésentes ni cyan agressif).

- **Zéro écart fonctionnel ou ergonomique :** mêmes vues, mêmes dispositions, mêmes emplacements, mêmes libellés français, mêmes boutons, mêmes options, mêmes caractéristiques, mêmes comportements, mêmes actions, mêmes menus, mêmes raccourcis et mêmes états que dans `egui`.
- **Toujours partir de l’existant :** le code `egui` courant et la fenêtre `egui` lancée par défaut font foi à tout moment.
- **Comparaison obligatoire Ancien (`egui`) ↔ Nouveau (`--ui=v2`) :** aucun lot ne peut être déclaré terminé sans contrôle comparatif complet côte à côte (inventaire code + vérification contrôle par contrôle, action par action, état par état et comparaison visuelle). Tout oubli ou comportement modifié est bloquant.
- **Sources synchronisées (`pnpm` uniquement) :** toute livraison UI v2 doit mettre à jour les sources Svelte/TS/CSS dans `resources/ui-v2/src/` et reconstruire `resources/ui-v2/dist/index.html` avec `pnpm` (jamais `npm`, jamais de `dist/index.html` livré sans ses sources `src/`).

## Point de sauvegarde pré-migration (`egui`)
- **Branche de sauvegarde Git :** `backup/pre-ui-v2-egui-2026-12-03` (poussée sur `github`)
- **Commit de référence :** `5872253b`
- **Branche de travail active :** `main`

## Lancement
- **Mode par défaut (`egui` complet — référence de parité) :**
```powershell
cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
```
- **Mode UI v2 en chantier contrôlé (`--ui=v2`) :**
```powershell
cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --ui=v2
```
- **Mode développement frontend avec `pnpm` (obligatoire après toute édition de `resources/ui-v2/src/`) :**
```powershell
cd native/track-content-desktop/resources/ui-v2
pnpm install
pnpm check
pnpm build
```

## Méthode stricte : audit complet, portage 1:1 vue par vue et comparaison systématique
Aucune vue du Studio ni du shell n'est refaite de zéro ou remplacée par un gabarit générique. Pour **chaque vue**, les 4 portes suivantes sont obligatoires :
1. **Audit exhaustif de l’existant `egui` :** lecture complète du code `egui` propriétaire et de tous ses sous-modules + observation de l’écran `egui` réel.
2. **Fiche de parité validée :** liste exhaustive des zones, dispositions, emplacements, colonnes, sous-onglets, libellés exacts, boutons, options, menus contextuels, raccourcis, états et contrats Rust.
3. **Portage miroir 1:1 :** implémentation dans `src/ui_bridge/` + `resources/ui-v2/src/` (compilé via `pnpm build`), sans changer ni disposition ni comportement, en appliquant uniquement les 3 améliorations visuelles/interaction autorisées.
4. **Comparaison bloquante Ancien (`egui`) ↔ Nouveau (`--ui=v2`) :** contrôle côte à côte de chaque détail, bouton, option, état et action contre `egui`. Corriger tout défaut constaté avant de cocher la vue.

### Suivi des 10 vues Studio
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
