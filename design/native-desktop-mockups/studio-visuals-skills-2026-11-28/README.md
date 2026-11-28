# Studio de montage · Visuels — Section Skills (28 novembre 2026)

## Objectif

Ajouter un troisième onglet **`Skills`** dans **VUES DU STUDIO → Visuels** (`EditingStudioView::ScriptVisuals`), à côté de **Visuels** et **Script & Passages**, afin de proposer des cartes de skills dédiées à la recherche Internet et documentaire (routeur multi-sources, stock vidéo public, Wikimedia/Wikidata, Internet Archive, Musées & NASA, Icônes & SVG, YouTube & Clips, Recherche Web & presse).

## Comparaison code ↔ capture de référence

- **Capture de référence :** [`editing-studio-script-visuals.png`](../studio-workspace-redesign-2026-11-23/post-implementation/editing-studio-script-visuals/current/editing-studio-script-visuals.png) (`1280 × 820`, profil diagnostique).
- **Barre d'onglets actuelle :** `Visuels`, `Script & Passages`, compteurs (`1 propositions · 1 placements · 0 à illustrer`), bouton `Importer depuis un montage…` (`src/app/editing_studio_script_visuals_ui.rs`).
- **Modèle réutilisé :** grille de cartes et gestionnaire CRUD/corbeille/guide Markdown de `src/app/editing_studio_skills_ui.rs` et `src/app/editing_studio_skill_manager_ui.rs` (déjà utilisés dans **Texte**, **Montage vidéo** et **Audio**).

## Maquette déterministe & contrôle visuel

- **Maquette :** [`proposal-visuels-skills-1280x820.png`](proposal-visuels-skills-1280x820.png) (`1280 × 820`).
- **Revue avant code :**
  - Les deux onglets existants (`Visuels`, `Script & Passages`), les compteurs et `Importer depuis un montage…` restent préservés à l'identique.
  - Le nouvel onglet `Skills` remplace uniquement la zone supérieure (`top_height`) tout en gardant la timeline synchronisée **PISTES DE SYNCHRO** (`Script / Passages`, `Voix · Waveform`, `Visuels (V1)`) visible dessous : l'utilisateur peut cliquer un passage sur la timeline et voir immédiatement la bannière `Cible :` se mettre à jour avant de copier la consigne.
  - Les 8 cartes suivent la grille responsive 4 colonnes (`>= 480 pt`) / 2 colonnes (`< 480 pt`), avec filtre par catégorie, `＋ Ajouter`, `↺ Restaurer`, bouton copier `📋` et menu `⋮` (Fiche `.md`, Informations, Modifier, Supprimer).

## Propriétaires et fichiers cibles

- Domaine : `src/editing_studio/skill_catalog.rs` (`SkillSection::VisualResearch`), `src/editing_studio/visual_research_skills.rs`, `src/editing_studio/skills_edit.rs`, `resources/editing-studio/visual-skills/*.json|*.md`.
- Interface : `src/app/app_state.rs` (`ScriptVisualsSection::Skills` + champs d'état `visual_research_*`), `src/app/editing_studio_script_visuals_ui.rs`, `src/app/editing_studio_skills_ui.rs`, `src/app/editing_studio_skill_manager_ui.rs`.
- Live / CLI / Schémas : `src/app/agent_skills_live.rs`, `src/app/agent_snapshot.rs`, `src/agent_cli/editing_studio/skills.rs`, `src/agent_runtime/contract.rs`, `schemas/skills-*.json`, `schemas/desktop-command.v1.schema.json`.

## Vérification post-build & Audit visuel (28 novembre 2026)

### Captures diagnostiques (`--features gui-diagnostics`, `1280 × 820`)

- **Grille Skills dans Visuels :** [`editing-studio-script-visuals-skills-1280x820.png`](post-build/editing-studio-script-visuals-skills-1280x820.png) (`194 430 o`, SHA-256 `85DF13C0072D9BE80826FACD8A3A9416C028B8A78F605868316BF5DD4E0007CD`, fixture `TRACK_GUI_SCRIPT_VISUALS_SECTION=skills`).
- **Modale de guide Markdown :** [`editing-studio-script-visuals-skills-guide-1280x820.png`](post-build/editing-studio-script-visuals-skills-guide-1280x820.png) (`630 047 o`, SHA-256 `C6E4394B8315AC4B047438296BBC50AA5B3E65837A4081A54E4C6B7C44EA80B2`, fixture `TRACK_GUI_VISUAL_SKILL_GUIDE=web_media_research_router`).

### Audit code & revue visuelle par rapport à la maquette

- **Parité avec la maquette (`proposal-visuels-skills-1280x820.png`) :**
  - Les trois onglets (`Visuels`, `Script & Passages`, `Skills`), le récapitulatif (`1 propositions · 1 placements · 0 à illustrer`) et `Importer depuis un montage…` tiennent sur une seule ligne sans troncature ni chevauchement.
  - La bannière `Cible : "la lumière traverse la vieille ville" (1.00s–4.20s) · 0 à illustrer` se synchronise sur le passage sélectionné, au-dessus des filtres (`Tous (8)`, `Routeur (1)`, `Stock Vidéo (1)`, `Archives & Musées (3)`, `Vecteurs & SVG (1)`, `YouTube & Web (2)`) et de la grille 4×2 uniforme (`4 colonnes`).
  - Les pistes inférieures (`PISTES DE SYNCHRO` + `Aperçu Vidéo (PiP)`) restent visibles sous la grille.
  - La modale de fiche affiche un voile limité au Studio, un contour `ACCENT()` net, `Copier la consigne` (avec repli sur composition vierge si aucune composition n'est active dans `ScriptVisuals`) et `Fermer`.
- **Correctifs issus de la revue :**
  - Repli `Composition::blank` ajouté dans `render_skill_guide_modal_window` pour garantir que `📋 Copier la consigne` fonctionne même si `workspace.composition.active` est `None` dans **Visuels**.
  - `desktop_main` / binaire diagnostique debug : nécessite `/STACK:8388608` sous MSVC lors de l'exécution locale du binaire `--features gui-diagnostics` non optimisé.
- **Limites non couvertes par la capture synthétique :** clics interactifs en direct dans la fenêtre utilisateur déjà ouverte (le processus en cours d'exécution reste sur son binaire antérieur tant qu'il n'est pas redémarré).

### Tests exécutés après la dernière édition

- `cargo fmt --check`, `cargo check --tests` (0 erreur, 0 nouvel avertissement)
- `cargo test ... skill` : **42/42 réussis** (dont `visual_research_skills_catalog_loads_all_skills` et `visual_research_skills_catalog_and_prompt_generation`)
- `cargo test ... schema` : **30/30 réussis** ; `cargo test ... lot4_skills` : **1/1 réussi**
- Note hors périmètre : `cargo test ... script_visuals` passe **76/77** (1 échec préexistant dans `transfer_all_dry_run_then_confirm_inserts_three_verified_images_at_requested_times` car le projet éphémère de test est absent de `project/` canonique).
