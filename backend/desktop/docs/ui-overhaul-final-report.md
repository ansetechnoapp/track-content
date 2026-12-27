# Refonte UI/UX (Lots 1 à 4) — rapport de validation

Date : 2026-12-24. Arbre de travail sur `main`, HEAD `e7cbc271`, modifications non committées.

## Verdict

> La note finale (lot 1.182.0) figure en fin de document ; elle remplace les constats visuels intermédiaires.

Compilation, Clippy, UI et porte de maintenance sont verts. Il reste **un test intermittent** et **des écarts visuels**. Aucun fichier source n'a été modifié pendant la validation.

## Condition préalable

`G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\bridge-status.json` : `state = idle`, `lastStatus = SUCCES`, `lastBundle = tc_v1.176.0_ui_overhaul_lot4_hub_and_browser.zip`.
Les dossiers `.bridge-backups` des lots 1.173.0 à 1.176.0 sont présents. (`repomix/04_reports/bridge-status.json` est un ancien statut, resté à 1.42.0.)

## Portes

Cargo sur les 8 cœurs logiques, sans `--jobs`.

| Porte | Résultat | Durée |
|---|---|---:|
| `pnpm check` | 0 erreur, 4 avertissements | 79 s |
| `pnpm build` | OK | 54 s |
| `cargo clippy --workspace --bins --tests -- -D warnings` | 0 erreur, 0 avertissement | 178 s |
| `cargo test --bin track-content-desktop` (1er passage) | **348 réussis, 1 échec**, 2 ignorés | 127 s |
| Même commande, 3 rejeux | 349 réussis, 0 échec, 2 ignorés (à chaque fois) | |
| `Invoke-MaintenanceGate.ps1` | PASS (FAIL 0, WARN 0), tests du workspace inclus, en `--test-threads=1` | 657 s |
| `cargo build --bin track-content-desktop` | OK | 55 s |

Au premier passage, `parity_contract` : 4/4, `ui_v2::tests` : 8/8, `shell_handlers` : 3/3.

### Test intermittent

- Test : `ui_bridge::tests::api_media_returns_no_cache_etag_and_304_on_if_none_match`
- Position : `src/ui_bridge/mod.rs:1395:42`
- Erreur : `read resp: Os { code: 10054, kind: ConnectionReset }`
- 1 échec sur 4 passages en parallèle. `src/ui_bridge` n'a aucune modification par rapport à HEAD. La cause n'est pas établie.

### Avertissements `svelte-check` (accessibilité)

| Fichier : ligne:colonne (sous `resources/ui-v2/`) | Règle |
|---|---|
| `src/components/governance/GovernanceDecisionInbox.svelte:291:3` | `a11y_no_noninteractive_element_interactions` |
| `src/components/studio/audio/AudioMixerConsole.svelte:174:7` | `a11y_interactive_supports_focus` |
| `src/components/studio/frame-design/FrameDesignCanvasStage.svelte:310:2` | `a11y_no_noninteractive_element_interactions` |
| `src/components/production/CreatorsRadarManageDrawer.svelte:109:3` | `a11y_no_noninteractive_element_to_interactive_role` |

Le build Vite signale aussi des imports à la fois dynamiques et statiques (`workspaceHub`, `creatorsRadar`, `autopilot`, depuis `src/lib/state/shellPushHandlers.ts`) : sans erreur, mais ces imports dynamiques ne découpent rien.

Modularité : aucun fichier Rust au-delà de 200 Ko, 15 entre 100 et 200 Ko, aucun fichier UI au-delà de 45 Ko. Entrée JS : 85,1 Ko (limite 205 Ko).

## Vérification dans l'application

Méthode : binaire debug lancé sur un profil isolé (dossier temporaire), piloté par le port de débogage WebView2. Les paliers sont **émulés** (`Emulation.setDeviceMetricsOverride`) ; la fenêtre native n'a pas été redimensionnée. Le profil n'a aucun média : les vues sont à l'état vide.

| Contrôle | Résultat |
|---|---|
| Paliers 1920×1080, 1440×900, 1180×780, 980×680 | Aucun défilement horizontal de page, aucun bouton hors écran (barre de titre et coquille) |
| Gouttières 12 px, Montage | Conformes à gauche et à droite aux 4 paliers |
| Gouttières, Motion | **18 px** (voir écart 2) |
| Menu contextuel | S'ouvre, reste dans l'écran (testé au coin bas droit), monté sur `body`, se ferme au clic extérieur et avec Échap ; dans un champ, ajoute Copier et Coller. Déclenché par événement synthétique ; les actions n'ont pas été exécutées |
| Flash au démarrage | Partiel : en thème clair, le fond clair est posé avant le chargement de l'application (rechargement de page). Le démarrage à froid de la fenêtre native **n'a pas été filmé** |

### Écarts visuels

1. **La capsule de chaîne reste affichée sous 1180 px** (117 px à 980, `display: flex`). La règle `src/styles/shell-overhaul.css:294` (`display: none`) est sans effet. Cause probable : `.workspace-capsule` dans `src/components/Titlebar.svelte:628`, style de composant de même spécificité chargé après. À 980 px, `.tb-left` déborde de 61 px et la capsule projet dépasse sa colonne (bord droit 351 px, colonne centrale à partir de 296 px) ; aucun recouvrement visible sur la capture.
2. **Motion : gouttière de 18 px** au lieu de 12. `.motion-workspace-shell` ajoute `padding: 6px` (`src/styles/studio-motion-workspace.css:7`).
3. **Motion : la carte « Caméra & Focus Optique » est coupée** vers y = 355, avec du vide dessous (boutons « Poser clé ici » à moitié visibles), à 980 et 1440 px. Cause non établie.
4. **Onglets Médias tronqués** : « Banques » à 1440 px avec barre latérale ; « Sous-proj. » et le champ « Filtrer » à 980 px.
5. Sous 1080 px en Studio, la barre latérale se replie et **ne revient pas** quand la fenêtre est ré-élargie (`src/lib/workspaceLayout.svelte.ts`, fonction `init`). C'est peut-être voulu.

Les écarts 3 et 4 n'ont pas été comparés à la version d'avant la refonte : ils peuvent lui être antérieurs.

Captures : [avec barre latérale, 1440](ui-overhaul-final-report/home-l.png) · [Montage 1440](ui-overhaul-final-report/studio-monter-l.png) · [Montage 980](ui-overhaul-final-report/home-s.png) · [Motion 980](ui-overhaul-final-report/studio-motion-s.png) · [menu contextuel](ui-overhaul-final-report/ctx-input.png)

## À savoir avant de committer

- `resources/ui-v2/dist/` est suivi par Git : le build a remplacé les fichiers à nom haché. Committer les suppressions **et** les nouveaux fichiers avec les sources.
- La porte a réécrit `docs/maintenance-gate-report.md` et l'a copié dans `04_reports` sur Drive.
- Le diff des sources ne montre aucune ligne `#[test]` supprimée. Les autres suppressions de code n'ont pas été relues.

## Tailles des fichiers modifiés

Chemins relatifs à `native/track-content-desktop/`, par rapport à HEAD.

| Fichier | Octets | Lignes |
|---|---:|---|
| `resources/ui-v2/index.html` | 1537 | +28 / -0 |
| `resources/ui-v2/src/App.svelte` | 19352 | +137 / -4 |
| `resources/ui-v2/src/components/PopoverHost.svelte` | 27979 | +27 / -27 |
| `resources/ui-v2/src/components/Titlebar.svelte` | 24570 | +110 / -75 |
| `resources/ui-v2/src/components/WorkPanel.svelte` | 17797 | +77 / -26 |
| `resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` | 17990 | +101 / -21 |
| `resources/ui-v2/src/components/governance/GovernanceScreen.svelte` | 7496 | +17 / -6 |
| `resources/ui-v2/src/components/motion/MotionTemplatesView.svelte` | 24027 | +71 / -59 |
| `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` | 10679 | +21 / -10 |
| `resources/ui-v2/src/components/production/CreatorsRadarView.svelte` | 13192 | +39 / -8 |
| `resources/ui-v2/src/components/screens/ProjectsScreen.svelte` | 15153 | +343 / -202 |
| `resources/ui-v2/src/components/screens/home/HomeScreen.svelte` | 9159 | +27 / -18 |
| `resources/ui-v2/src/components/screens/scripts/AgentScriptsHeader.svelte` | 12130 | +44 / -31 |
| `resources/ui-v2/src/components/screens/settings/SettingsScreen.svelte` | 13037 | +47 / -53 |
| `resources/ui-v2/src/components/skills/SkillsHubScreen.svelte` | 11388 | +10 / -9 |
| `resources/ui-v2/src/components/studio/ExpandedPreviewModal.svelte` | 606 | +0 / -12 |
| `resources/ui-v2/src/components/studio/StudioComparisonView.svelte` | 14379 | +34 / -23 |
| `resources/ui-v2/src/components/studio/StudioInspector.svelte` | 16736 | +57 / -26 |
| `resources/ui-v2/src/components/studio/StudioMontageView.svelte` | 23490 | +221 / -167 |
| `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | 35951 | +13 / -16 |
| `resources/ui-v2/src/components/studio/audio/AudioMixerConsole.svelte` | 17164 | +38 / -12 |
| `resources/ui-v2/src/components/studio/audio/AudioPausesSection.svelte` | 7494 | +100 / -14 |
| `resources/ui-v2/src/components/studio/audio/AudioVoiceGeneratorTab.svelte` | 27284 | +257 / -246 |
| `resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte` | 39032 | +245 / -241 |
| `resources/ui-v2/src/components/studio/inspector/InspectorProjectDetails.svelte` | 6072 | +15 / -13 |
| `resources/ui-v2/src/components/studio/inspector/InspectorTextTab.svelte` | 13120 | +72 / -75 |
| `resources/ui-v2/src/components/studio/inspector/LiveSceneElementInspector.svelte` | 16263 | +154 / -65 |
| `resources/ui-v2/src/components/studio/motion-workspace/LiveSceneLayersPanel.svelte` | 9418 | +57 / -30 |
| `resources/ui-v2/src/components/studio/motion-workspace/MotionActionBarsTimeline.svelte` | 14394 | +15 / -0 |
| `resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte` | 15162 | +26 / -84 |
| `resources/ui-v2/src/components/studio/motion-workspace/MotionVectorAppearanceCard.svelte` | 16197 | +201 / -149 |
| `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` | 14192 | +23 / -12 |
| `resources/ui-v2/src/components/studio/preview/PreviewExpandedBar.svelte` | 2051 | +59 / -27 |
| `resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` | 16532 | +15 / -14 |
| `resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte` | 13380 | +18 / -0 |
| `resources/ui-v2/src/components/studio/text/CapcutCaptionsTab.svelte` | 9708 | +221 / -66 |
| `resources/ui-v2/src/components/studio/text/TextCreativeSystemSection.svelte` | 12173 | +5 / -4 |
| `resources/ui-v2/src/components/studio/text/TextScriptTab.svelte` | 15585 | +204 / -141 |
| `resources/ui-v2/src/components/studio/timeline/TimelineContextMenu.svelte` | 22767 | +361 / -347 |
| `resources/ui-v2/src/components/studio/video-review/VideoReviewCommentsPanel.svelte` | 27067 | +110 / -66 |
| `resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` | 29844 | +83 / -58 |
| `resources/ui-v2/src/main.ts` | 364 | +1 / -0 |
| `resources/ui-v2/src/styles/tokens.css` | 6697 | +97 / -67 |
| `src/ui_v2/mod.rs` | 28657 | +22 / -2 |
| `resources/ui-v2/src/components/AppContextMenu.svelte` | 1871 | nouveau |
| `resources/ui-v2/src/components/common/ScrubNumber.svelte` | 8002 | nouveau |
| `resources/ui-v2/src/lib/workspaceLayout.svelte.ts` | 5112 | nouveau |
| `resources/ui-v2/src/styles/shell-overhaul.css` | 6527 | nouveau |
| `resources/ui-v2/src/styles/studio-nle-overhaul.css` | 6030 | nouveau |

## Contre-vérification du lot 1.177.0 (2026-12-24)

**Verdict : 4 points sur 5 corrigés. Le point 4 (onglets Médias) ne l'est que partiellement.**

Condition préalable : `state = idle`, `lastStatus = SUCCES`, `lastBundle = tc_v1.177.0_ui_overhaul_polish_fixes.zip`.

| Commande | Résultat |
|---|---|
| `pnpm check` | 0 erreur, 3 avertissements (au lieu de 4) |
| `pnpm build` | OK, `dist/` resynchronisé |
| `cargo build --bin track-content-desktop` | OK, 0 avertissement |

`cargo clippy`, `cargo test` et la porte de maintenance n'ont **pas** été relancés (hors demande) : les résultats plus haut portent sur le lot 1.176.0.

Même méthode qu'au premier passage : profil isolé sans média, tailles émulées.

| Point | Verdict | Mesure |
|---|---|---|
| 1. Capsule chaîne et `.tb-left` | **Corrigé** | Capsule en `display: none` à 1180 et 980 ; aucun débordement, tous les boutons de `.tb-left` sont dans sa largeur |
| 2. Gouttières Motion | **Corrigé** | 12 px à droite en Plateau et Pro aux 4 paliers ; bords haut et bas à 12 px aussi en Scène ; 12 px à gauche sans barre latérale |
| 3. Carte « Caméra & Focus Optique » | **Corrigé** | Complète, « Poser clé ici » (bas à y = 362) non recouvert aux 4 paliers ; à 980×680 la carte suivante se lit par défilement |
| 4. Onglets Médias | **Partiel** | Voir ci-dessous |
| 5. Retour de la barre latérale | **Corrigé** | Repliée à 980, toujours repliée à 1150, rétablie à 1200 et à 1440 |
| `AudioMixerConsole.svelte:174` | **Disparu** | `tabindex="-1"` ajouté |

### Reste à corriger (point 4)

- **980 px** : « Projet (0) » et « Sous-proj. » sont coupés avec des points de suspension (5 et 8 px de trop). Le champ de filtre n'a plus de largeur utile (-1 px pour 98 px de texte indicatif).
- **1440 px avec barre latérale** : les 4 onglets sont lisibles, mais le texte indicatif du filtre reste coupé (« Filtrer les m », 40 px pour 98).

### Observations hors des 5 points

- **Nouvel effet à 1440 px** : la capsule chaîne est très tronquée (« Chaî… Créat… »), alors qu'on lisait « Chaîne Princ… » avant ce lot. Le nom du compte n'est masqué que sous 1360 px, et la capsule est passée de 180 à 148 px au maximum dans `Titlebar.svelte`.
- À 980 px en Plateau, les curseurs « Pan Y » et « Inclinaison » dépassent de quelques pixels le bord droit de la carte.
- À 980 px en Pro, le dernier outil de la barre verticale sort de son cadre. Ce mode n'avait pas été capturé au premier passage.

Captures : [Médias 1440](ui-overhaul-final-report/v177-media-1440.png) · [Montage 980](ui-overhaul-final-report/v177-montage-980.png) · [Motion 1440](ui-overhaul-final-report/v177-motion-1440.png) · [Motion 980](ui-overhaul-final-report/v177-motion-980.png) · [Motion Pro 980](ui-overhaul-final-report/v177-motion-pro-980.png)

## Verdict de clôture — lot 1.178.0 (2026-12-24)

**Clôture avec une réserve : 3 points sur 4 sont corrigés. La capsule chaîne reste tronquée.**

`bridge-status.json` : `idle`, `SUCCES`, `tc_v1.178.0_ui_overhaul_final_micro_fixes.zip`. `pnpm check` : 0 erreur, 3 avertissements d'accessibilité. `pnpm build` et `cargo build --bin track-content-desktop` : OK.

| Point | Verdict | Mesure |
|---|---|---|
| Onglets Médias et filtre, 980 et 1440 px | **Corrigé** | Aucun onglet tronqué (grille 2×2 à 980) ; texte indicatif : 98 px pour 164 disponibles à 980, 246 à 1440 avec barre latérale |
| Capsule chaîne à 1440 px | **Non corrigé** | « Chaîne Principale » : 41 px visibles sur 86 (affiché « Chaîn… »), capsule de 72 px. À 1920 px, le nom de chaîne et le nom du compte sont aussi tronqués (49 px sur 86) |
| « Pan Y » et « Inclinaison », 980 px Plateau | **Corrigé** | Curseurs arrêtés à x = 940, bord de carte à 951 |
| Barre d'outils, Motion Pro 980×680 | **Corrigé** | 13 boutons dans le cadre, sans défilement (hauteur 394 = contenu 394), boutons de 23 px ; le menu des formes s'ouvre hors de la barre, 7 options |

### Piste pour la capsule

Essai fait par injection CSS dans la page, **sans modifier les sources** : dans `src/styles/shell-overhaul.css`, remplacer le `flex: 0 1 220px` de `.tb-breadcrumb-group .project-capsule` par `flex: 0 1 auto`.

| Largeur | Nom de chaîne | Nom du compte |
|---|---|---|
| 1440 px | entier (86 sur 86) | masqué (voulu sous 1520) |
| 1920 px | entier (86 sur 86) | encore un peu tronqué (76 sur 86) |

Essai fait avec un titre de projet court (« 0911 ») : avec un titre long, la capsule projet se partagera la place.

### Périmètre

Profil isolé sans média, tailles émulées. `cargo clippy`, `cargo test` et la porte de maintenance n'ont pas été relancés depuis le lot 1.176.0 ; les lots 1.177.0 et 1.178.0 n'ont touché que `resources/ui-v2/src` d'après leurs dossiers `.bridge-backups`. Le test `ui_bridge` intermittent signalé plus haut reste ouvert. Le démarrage à froid de la fenêtre native n'a pas été filmé.

Captures : [Médias 1440](ui-overhaul-final-report/v178-media-1440.png) · [Médias 980](ui-overhaul-final-report/v178-media-980.png) · [Plateau 980](ui-overhaul-final-report/v178-plateau-980.png) · [Pro 980](ui-overhaul-final-report/v178-pro-980.png) · [Menu formes](ui-overhaul-final-report/v178-pro-shape.png) · [Barre de titre 1920](ui-overhaul-final-report/v178-tb-1920.png)

## Verdict final — lot 1.179.0 (2026-12-24)

**Les critères demandés passent, mais la barre de titre se recouvre aux largeurs intermédiaires. Je déconseille de committer avant de l'avoir corrigé.**

`bridge-status.json` : `idle`, `SUCCES`, `tc_v1.179.0_ui_overhaul_capsule_flex_fix.zip`. `pnpm check` : 0 erreur, 3 avertissements d'accessibilité. `pnpm build` et `cargo build --bin track-content-desktop` : OK.

### Critères demandés

Titre long simulé en remplaçant le texte « 0911 » dans la page (aucune donnée modifiée).

| Critère | Titre court | Titre long |
|---|---|---|
| Nom de chaîne entier à 1440 px (86 sur 86) | Oui | Oui |
| Nom de chaîne entier à 1920 px | Oui | Oui |
| Nom du compte entier à 1920 px | Oui | Oui |
| Aucun débordement interne de `.tb-left` à 1440 et 1920 px | Oui | Oui (titre du projet abrégé par « … ») |

### Recouvrement découvert

`.tb-left` ne déborde pas en interne, mais les boutons de mode passent **par-dessus** lui, et débordent d'autant sur les icônes de droite.

| Largeur | 1181 | 1280 | 1360 | 1440 | 1521 |
|---|---:|---:|---:|---:|---:|
| Titre court | **42 px** | aucun | aucun | aucun | aucun |
| Titre long | **95 px** | **46 px** | **6 px** | aucun | aucun (0 px de marge) |

Aucun recouvrement à 980 ni à 1920 px. La capsule est devenue non rétrécissable dans ce lot (`flex: 0 0 auto`), ce qui est la cause probable ; la version précédente n'avait pas été mesurée à 1181 ni 1280 px.

### Correctif essayé (injecté dans la page, sources inchangées)

À placer dans `resources/ui-v2/src/styles/shell-overhaul.css` :

```css
@media (min-width: 1181px) {
  .titlebar .tb-center { min-width: 374px !important; }
}
@media (max-width: 1340px) {
  .titlebar .workspace-capsule { display: none !important; }
}
```

Résultat : aucun recouvrement à 980, 1181, 1280, 1360, 1440, 1521 et 1920 px avec les deux titres ; nom de chaîne entier à partir de 1360 px. Contreparties : la capsule chaîne disparaît sous 1341 px (au lieu de 1181), et à 1181 px avec le titre court la capsule projet est rognée de 3 px. Les `!important` servent à l'essai ; la version définitive peut s'en passer si la spécificité le permet.

### État pour le commit

Une fois le correctif appliqué et `dist/` reconstruit, committer les sources avec l'intégralité de `resources/ui-v2/dist/`, suppressions comprises. `cargo clippy`, `cargo test` et la porte de maintenance datent du lot 1.176.0 ; le test `ui_bridge` intermittent reste ouvert.

Captures : [titre long 1440](ui-overhaul-final-report/v179-long-1440.png) · [titre court 1920](ui-overhaul-final-report/v179-court-1920.png) · [recouvrement 1280](ui-overhaul-final-report/v179-overlap-1280.png)

## Clôture définitive — lot 1.180.0 (2026-12-24)

**La refonte est prête à committer. Il reste un défaut mineur, invisible, décrit ci-dessous.**

`bridge-status.json` : `idle`, `SUCCES`, `tc_v1.180.0_ui_overhaul_titlebar_overlap_fix.zip`. `pnpm check` : 0 erreur, 3 avertissements d'accessibilité. `pnpm build`, `cargo build` et `cargo test --bin track-content-desktop` (349 réussis, 0 échec, 2 ignorés) : OK.

### Barre de titre

Largeurs : 980, 1180, 1181, 1280, 1341, 1360, 1440 et 1920 px, titre court (« 0911 ») et titre long simulé dans la page.

| Contrôle | Résultat |
|---|---|
| Recouvrement entre boutons de `.titlebar` | Aucun |
| Bouton hors écran | Aucun |
| Capsule projet rognée par sa colonne | Aucune (0 px) ; le titre long est abrégé par « … » |
| Nom de chaîne à 1440 et 1920 px | Entier (86 sur 86) |
| Nom du compte à 1920 px | Entier (86 sur 86) |

La capsule chaîne est masquée à 1280 px et en dessous ; c'est le choix de ce lot.

### Défaut restant

Avec un **titre long**, la zone de déplacement de fenêtre `.tb-drag` (transparente) recouvre le bord droit de la capsule projet : **2 px à 1440**, 7 px à 1430, 10 px à 1421, rien à partir de 1450. Un clic sur cette bande n'ouvre pas le menu du projet. Rien n'est visible à l'écran.

Correctif essayé dans la page (sources inchangées) : dans `resources/ui-v2/src/styles/shell-overhaul.css`, porter de `1420px` à `1520px` le seuil de la règle `.titlebar .tb-drag`. Le recouvrement tombe à 0 px de 1421 à 1521 px.

### Commit

L'index Git contient déjà des fichiers sans rapport avec la refonte (`.agents`, `medias`, `project`, rapports `docs/niche-bootstrap`). **Un `git commit` sans chemins les emporterait, et n'emporterait pas la refonte.** Depuis la racine du dépôt :

```sh
P="native/track-content-desktop/resources/ui-v2 native/track-content-desktop/src/ui_v2/mod.rs native/track-content-desktop/docs/ui-overhaul-final-report.md native/track-content-desktop/docs/ui-overhaul-final-report"
git add -A -- $P
git commit -m "feat(studio): refonte UI/UX lots 1 a 4 et correctifs" -- $P
```

`-A` prend les suppressions dans `dist/`. Les fichiers référencés par `dist/index.html` existent. `docs/maintenance-gate-report.md` n'est pas inclus : sa dernière version date de la passe sur le lot 1.176.0, à ajouter si tu veux la conserver. `cargo clippy` et la porte de maintenance n'ont pas été relancés depuis ce lot.

Captures : [980](ui-overhaul-final-report/v180-court-980.png) · [1181, titre long](ui-overhaul-final-report/v180-long-1181.png) · [1440, titre long](ui-overhaul-final-report/v180-long-1440.png) · [1920, titre long](ui-overhaul-final-report/v180-long-1920.png)

## Confirmation finale — lot 1.181.0

`pnpm check` : 0 erreur, 3 avertissements. `pnpm build` et `cargo build --bin track-content-desktop` : succès. Seul changement du lot : la règle `.titlebar .tb-drag` rejoint le bloc `@media (max-width: 1520px)` de `shell-overhaul.css`.

Mesures dans l'application (profil isolé, largeurs émulées) :

| Largeur | Titre | Recouvrement `.tb-drag` / capsule projet |
|---|---|---|
| 1421 px | long | **0 px** |
| 1440 px | long | **0 px** |
| 980, 1180, 1181, 1280, 1341, 1360, 1430, 1520, 1920 px | court et long | 0 px |

Aux mêmes largeurs : aucun bouton n'en recouvre un autre ni ne sort de la barre.

### Limite restante, au-dessus du nouveau seuil (titre long seulement)

| Largeur | 1521 | 1525 | 1530 | 1535 | 1540 | 1545 | 1550 | 1560 | 1580 et plus |
|---|---|---|---|---|---|---|---|---|---|
| Recouvrement (px) | 18 | 18 | 17,5 | 15 | 12,5 | 10 | 7,5 | 2,5 | 0 |

Au-dessus de 1520 px, la capsule projet passe de 190 à 220 px et la zone de déplacement, transparente, en couvre le bord droit. Le seuil de 1520 px proposé à la passe précédente était donc insuffisant.

Correctif essayé par injection, non appliqué aux sources : porter le seuil de tout ce bloc de `1520px` à `1600px`. Résultat : 0 px à 1421, 1440, 1520, 1521, 1540, 1560, 1580, 1600, 1601, 1610, 1680 et 1920 px.

## Note finale — lot 1.182.0

Seul changement : le seuil du bloc de `shell-overhaul.css` passe de `1520px` à `1600px`. `pnpm check` : 0 erreur, 3 avertissements. `pnpm build` et `cargo build --bin track-content-desktop` : succès.

**La limite signalée au lot 1.181.0 (1521 à 1565 px) est levée.** Recouvrement entre `.tb-drag` et la capsule projet, titre long, dans l'application (profil isolé, largeurs émulées) :

| Largeur | 1521 | 1565 | 1601 | 1920 |
|---|---|---|---|---|
| Recouvrement | **0 px** | **0 px** | **0 px** | **0 px** |

Également 0 px à 980, 1181, 1341, 1421, 1440, 1520, 1535, 1550, 1580, 1600, 1610, 1680 et 2560 px, avec titre court comme long. À ces largeurs, aucun bouton n'en recouvre un autre ni ne sort de la barre.

Observation : avec un titre long, la capsule projet mesure 190 px à 1520 px, 147 px de 1521 à 1600 px (le nom du compte s'affiche à partir de 1521 px), puis 220 px à partir de 1601 px. Le titre y est abrégé davantage, sans rognage de la capsule.
