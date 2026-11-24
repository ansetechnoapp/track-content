# Refonte de la Sidebar — Option 1 — 24 novembre 2026

Cette fiche accompagne l’implémentation demandée du plan Option 1. Elle isole cette refonte de la Sidebar Projets unifiée et de la première insertion de navigation globale, toutes deux documentées séparément.

## Référence pré-code

La capture live [baseline-live-studio-1920x1028.png](baseline-live-studio-1920x1028.png) montre la vue **Montage vidéo** à 1920 × 1028, Sidebar ouverte, projet actif **Maison dans la forêt**. L’en-tête du Studio est sur deux rangées, les destinations globales sont verticales, le CTA est après les vues et **Projets (15 projets)** est replié.

Le statut live a identifié le processus Desktop, son viewport et son projet; le snapshot egui n’a pas cliqué ni changé l’écran. Le binaire utilisé et l’horodatage du source sont consignés dans la [spécification](implementation-spec.md). Le centre de montage visible dans cette image est la vraie fenêtre; le texte et les boutons contenus dans la Sidebar correspondent au code inspecté.

## Proposition déterministe

Les deux propositions déterministes sont prêtes : [1920 × 1028 depuis la référence live](proposal-studio-1920x1028.png) et [1280 × 820 depuis la capture diagnostique](proposal-studio-1280x820.png). Elles montrent une rangée d’en-tête de 28 px, le CTA sous la recherche facultative, les quatre destinations globales, puis les vues du Studio remontées et l’arborescence Projets sans réserve basse.

Le rendu ne redessine que la Sidebar; les pixels du centre restent ceux de la capture choisie. La géométrie, les libellés, les mappages d’actions et les états sont spécifiés dans [implementation-spec.md](implementation-spec.md). Le script déterministe est [render-proposal.ps1](render-proposal.ps1).

Les baselines diagnostiques proviennent du même build courant (`gui-diagnostics`, SHA-256 `89435c3c3786719818610f7d7cfb7e6b1ef5433dca7099fdb7d0fd9df1b9baf3`) et d’une fixture synthétique sans média ni brouillon réel : [1280 × 820](baseline-diagnostic-1280x820/capture-sidebar-open/editing-studio-montage-video.png) et [1920 × 1028](baseline-diagnostic-1920x1028/capture-sidebar-open/editing-studio-montage-video.png). Les manifestes indiquent `fixtureRevisionUnchanged: true`. La ligne de projet de la fixture utilise un titre/identifiant longs qui se chevauchent; ce défaut de représentation préexistant à la refonte ne sert pas à évaluer les commandes de Sidebar.

## Critique de conception

- La hiérarchie met le CTA sous le contexte et la recherche, avant les raccourcis transversaux et les vues de montage.
- Le dock d’icônes économise la hauteur de plusieurs rangées et conserve une cible de 26 px; les noms sont fournis par les tooltips et l’accessibilité, qui annonce aussi la destination active.
- L’icône seule réduit la lecture immédiate des destinations; les libellés natifs au survol et les noms d’accessibilité gardent leur sens sans rallonger la Sidebar.
- L’en-tête et le CTA restent à position stable quand les vues défilent; l’ouverture de recherche ajoute seulement le champ sous l’en-tête.
- Les captures post-build certifient le rendu de la fixture uniquement; elles ne certifient ni l’ordre clavier ni l’interaction native. La navigation et le statut accessible sont contrôlés dans le code.
- Le plan compte huit vues du Studio, tandis que `STUDIO_VIEWS` en déclare neuf, dont **Lecteur vidéo**. Les neuf destinations existantes sont conservées, sans en retirer une arbitrairement.
- Arbitrage confirmé pendant l’audit : « Scripts agents » reste une destination globale, soit quatre capsules dans le dock. La mesure de `ui.available_width()` et l’échantillonnage des captures corrigent l’estimation initiale : la rangée dispose de 185 px; le calcul de code donne quatre capsules de 43 × 26 px, avec trois espaces de 4 px et 0,5 px de marge logique de chaque côté. Le dock est centré par calcul explicite.

## Vérifications post-implémentation

Le bilan indépendant, les corrections d’audit, les commandes exactes et les empreintes vérifiées sont réunis dans le [rapport final d’audit](audit-final-2026-11-24.md).

### Captures diagnostiques après correction

Les deux captures finales utilisent le même binaire isolé `gui-diagnostics`, SHA-256 `4c389e92f496f4f7c44a43c83af6e378cae60a7ca1481e2db1e60fbf442b84aa`, et la même fixture synthétique, sans média ni brouillon réel. Les manifestes confirment `fixtureRevisionUnchanged: true` et `visualInspectionComplete: true`.

- [1920 × 1028 — capture finale à quatre capsules](post-audit-final-4capsules-1920x1028-sidebar-open/editing-studio-montage-video.png), SHA-256 `15e20efa4e1bc047f37e74817cd61d6cba74f523755d672c82d227784d5c224d`.
- [1280 × 820 — capture finale à quatre capsules](post-audit-final-4capsules-1280x820-sidebar-open/editing-studio-montage-video.png), SHA-256 `8a925a002878e50f8636c3798e046467a26cb4ebcbfb1f689e234867f7084f0b`.

La revue des deux images et l’échantillonnage des pixels confirment les quatre capsules, l’en-tête sur une rangée, le CTA au-dessus du dock, les vues du Studio et la section **Projets**. La ligne Projet synthétique présente un chevauchement de titre et d’identifiant; le lecteur noir **Préparation…** et les médias manquants viennent de la fixture, hors de cette refonte.

### Format, compilation et tests

- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` : passe.
- `git diff --check` : passe.
- `cargo check --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --locked --offline --jobs 2 --target-dir native/track-content-desktop/target/sidebar-option1-baseline` : passe avec neuf avertissements de code mort dans des modules voisins; aucun avertissement d’import inutilisé dans Scripts agents.
- `cargo test --quiet --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --locked --offline --jobs 2 --target-dir native/track-content-desktop/target/sidebar-option1-baseline -- --format terse` : **1 353 réussis, 0 échec, 4 ignorés** (1 357 exécutés).
- Build `gui-diagnostics` isolé : passe; aucune release ni fenêtre live n’a été remplacée.

Ces captures ne valident pas les clics, l’ouverture réelle des menus, le focus clavier, le DPI physique ou la navigation depuis Home/Production/Settings. Le mapping `NavigateTo` et `WidgetInfo::selected` sont vérifiés dans le code; `actionParityTested` reste faux dans les manifestes.
