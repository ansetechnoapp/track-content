# Audit final — Sidebar Option 1 — 24 novembre 2026

## Résultat

L’Option 1 est implémentée dans la Sidebar native. L’arbitrage confirmé pendant l’audit conserve **Scripts agents** : le dock compte donc quatre destinations globales. Les neuf vues existantes du Studio, dont **Lecteur vidéo**, restent présentes.

L’audit a détecté et corrigé deux défauts d’interface :

- `WidgetInfo::labeled` n’exposait pas l’état actif aux technologies d’assistance. Les boutons appellent maintenant `WidgetInfo::selected(..., is_active, label)`.
- `Layout::with_main_align(Center)` ne centrait pas le dock dans le layout horizontal. Les rectangles de quatre capsules sont calculés explicitement puis centrés.

L’audit géométrique a aussi corrigé une erreur dans la première version de cette documentation : la largeur disponible mesurée par `ui.available_width()` est **185 px**, pas 183 px. Le calcul du code donne `floor((185 − 3 × 4) / 4) = 43 px`; la rangée occupe 184 px et laisse 0,5 px de marge logique de chaque côté. Les bords gauches calculés sont x=11,5, 58,5, 105,5 et 152,5. Les captures confirment le placement, avec les bords anticrénelés visibles autour des capsules.

## Revue du code

- `project_selector_ui.rs` rend le sélecteur et les deux actions d’en-tête sur une rangée de 28 px. Le CTA est dessiné une seule fois sous l’en-tête ou le champ de recherche; son ancien appel en bas du Studio a été supprimé.
- Le dock dessine quatre capsules de 43 × 26 px, séparées de 4 px. Chaque capsule a son icône, son interaction, son infobulle native, son nom accessible et son état visuel normal, survolé ou actif.
- Les capsules émettent chacune une demande `NavigateTo(Screen::…)`; la coque réutilise `open_or_focus_tab` pour activer l’onglet correspondant.
- L’ajout de la capsule Scripts agents a révélé des erreurs de visibilité, d’imports et de correspondance d’écran dans le module concerné. Elles ont été corrigées, avec les vues Bureau et Actifs complétées. Une revue indépendante des chemins de navigation et de ces corrections n’a trouvé aucun autre défaut concret.
- Les neuf entrées `STUDIO_VIEWS`, leur ordre et leurs comportements, ainsi que l’accordéon **Projets**, sont conservés.

## Preuve visuelle

Les captures viennent du même exécutable isolé `gui-diagnostics`, SHA-256 `4c389e92f496f4f7c44a43c83af6e378cae60a7ca1481e2db1e60fbf442b84aa`. Les deux manifestes donnent les dimensions attendues, `fixtureRevisionUnchanged: true` et `visualInspectionComplete: true`.

| Viewport | Capture finale | SHA-256 |
|---|---|---|
| 1920 × 1028 | [editing-studio-montage-video.png](post-audit-final-4capsules-1920x1028-sidebar-open/editing-studio-montage-video.png) | `15e20efa4e1bc047f37e74817cd61d6cba74f523755d672c82d227784d5c224d` |
| 1280 × 820 | [editing-studio-montage-video.png](post-audit-final-4capsules-1280x820-sidebar-open/editing-studio-montage-video.png) | `8a925a002878e50f8636c3798e046467a26cb4ebcbfb1f689e234867f7084f0b` |

La revue des deux captures confirme l’en-tête sur une ligne, le CTA placé avant le dock, les quatre capsules sans débordement, les vues du Studio et la section **Projets**. L’inspection visuelle est enregistrée dans leurs manifestes. La proposition statique a été recalculée depuis le même relevé géométrique dans `render-proposal.ps1`.

La fixture est synthétique et ne contient ni vrais médias ni brouillon réel. Son long titre et identifiant se chevauchent dans la ligne Projet; le lecteur affiche **Préparation…** et les médias manquent. Ces artefacts sont aussi présents dans la baseline et ne sont pas causés par la refonte.

## Vérifications reproductibles

- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` : réussi.
- `git diff --check` : réussi.
- `cargo check --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --locked --offline --jobs 2 --target-dir native/track-content-desktop/target/sidebar-option1-baseline` : réussi. Il reste 9 avertissements de code mort dans des modules voisins; aucun avertissement d’import inutilisé dans Scripts agents.
- Build de `gui-diagnostics` isolé : réussi; le binaire de la fenêtre Desktop live n’a pas été remplacé.
- `cargo test --quiet --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --locked --offline --jobs 2 --target-dir native/track-content-desktop/target/sidebar-option1-baseline -- --format terse` : **1 353 réussis, 0 échec, 4 ignorés** (1 357 exécutés).

Commande de test exacte :

```powershell
cargo test --quiet --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --locked --offline --jobs 2 --target-dir native/track-content-desktop/target/sidebar-option1-baseline -- --format terse
```

## Limites

Les captures diagnostiques ne certifient pas les clics en fenêtre interactive, le focus clavier, l’ouverture réelle des menus, les tooltips en survol, le DPI physique, ni la navigation depuis chaque écran global. `actionParityTested`, `releasePackageTested` et `humanApprovalTested` restent `false` dans les manifestes; ces preuves ne sont pas revendiquées.
