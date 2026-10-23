# Audit des écrans natifs sans refonte — 22 octobre 2026

## Périmètre et méthode

Cet audit porte sur les destinations de `Screen` dans l’application Rust/egui, ses 18 entrées de `tool_catalog.rs`, et les deux références Stickman. Il distingue une proposition statique d’une refonte réellement implémentée. Les pages métier React `/tools` sont exclues : l’historique du projet les place explicitement hors périmètre des refontes natives.

La preuve de l’écran est une capture d’interface diagnostique archivée. Une capture du 8 octobre ou du 2 octobre montre l’état à sa date; elle ne prétend pas identifier le binaire qui serait lancé aujourd’hui. Le 22 octobre, aucun processus Track Content Desktop n’était ouvert, donc aucune capture live de tous les écrans n’était disponible.

**Décompte :** 3 destinations (`Projets`, `Importer les projets`, `Ressource Stickman`) et 14 des 18 modules n’ont pas de refonte appliquée. En comptant la bibliothèque de modèles Motion, qui est une vue secondaire distincte, cela fait **18 écrans/flux sans refonte appliquée**. La ressource Stickman est montrée dans ses deux variantes : test mouvement et modèle de scène. Compilation rapide, Sites et médias, Studio de montage et HyperFrames Studio ont des reprises partielles à terminer. Trois modules ont une refonte de page documentée ou appliquée dans le code : Voix, Vectorize et Scripts agents. La disposition Voix attend encore une compilation et une capture native.

## Écrans sans refonte appliquée

### Destinations principales et références

| Écran | État constaté | Preuve |
|---|---|---|
| Projets | Les écrans registre, création et import v5.19 sont des propositions; l’intégration au code n’est pas documentée. Les changements de sélecteur projet sont ciblés et ne constituent pas une refonte de cette page. | [Capture diagnostique, fixture active](../refonte-2026-10-08/observations/build-current/projects-current-v519-active.png) · [Dossier v5.19](../refonte-2026-10-08/v5.19-project-control/README.md) |
| Importer les projets | La proposition v5.19 sépare les parcours D1 et navigateur, mais le dossier ne documente pas son implémentation. | [Capture diagnostique du 2 octobre](../../../native/track-content-desktop/gui-diagnostics-20261002-readable/import.png) · [Dossier v5.19](../refonte-2026-10-08/v5.19-project-control/README.md) |
| Ressource Stickman · test mouvement | Aucune refonte de page n’a été retrouvée dans le registre des maquettes natives. | [Capture diagnostique du 2 octobre](../../../native/track-content-desktop/gui-diagnostics-20261002-readable/stickman-mocap.png) |
| Ressource Stickman · modèle de scène | Aucune refonte de page n’a été retrouvée dans le registre des maquettes natives. | [Capture diagnostique du 2 octobre](../../../native/track-content-desktop/gui-diagnostics-20261002-readable/stickman-template.png) |

### Modules de production

Les propositions v5.3 à v5.17 listées ci-dessous ne sont pas implémentées d’après leurs dossiers de suivi. Le [catalogue Rust](../../../native/track-content-desktop/src/tool_catalog.rs) fournit la liste canonique des modules. La preuve visuelle, module par module, est répartie entre les deux planches ci-dessous.

| Écran | État du suivi |
|---|---|
| Capture vidéo source | Proposition v5.3 seulement |
| Texte dynamique | Proposition v5.4 seulement |
| Paroles et transcription | Proposition v5.5 seulement |
| Pipeline audio Audacity | Proposition v5.6 seulement |
| Transitions CapCut | Proposition v5.7 seulement |
| Quiz vidéo | Proposition v5.8 seulement |
| Animation des captures CapCut | Proposition v5.9 seulement |
| Convertir les légendes CapCut | Proposition v5.10 seulement |
| Assembler Vidéo A + Vidéo B | Proposition v5.11 seulement |
| Motion · canevas | Proposition v5.12 seulement |
| Motion · bibliothèque de modèles | Proposition v5.13 seulement |
| HyperFrames · module de production | Aucune refonte implémentée établie; le dossier intitulé « Atelier HyperFrames » a une incohérence de périmètre décrite plus bas |
| Variations visuelles | Proposition v5.15 seulement |
| Classification des médias | Proposition v5.16 seulement |
| Dossiers et prompts | Proposition v5.17 seulement |

La proposition v5.13 est titrée **Atelier HyperFrames**, mais son manifeste et le texte de correspondance portent sur `motion_templates_screen`, qui se trouve dans le module Motion. Elle constitue la proposition de la **bibliothèque de modèles Motion**; elle ne prouve pas une refonte du module HyperFrames.

## Reprises partielles à terminer

Ces pages ont reçu des changements ciblés ou une refonte limitée à certains états, mais pas une refonte complète de tous leurs flux :

| Écran | Partie déjà reprise | Partie encore à reprendre | Preuve |
|---|---|---|---|
| Compilation rapide | Garde projectless et état lié sans rapport réorganisés en v5.25 | Parcours après inspection d’un rapport | [Capture post-build, rapport vide](../refonte-2026-10-08/observations/build-current/module-compilation-current-v525-active-final.png) |
| Sites et médias | Favoris, navigation Flow, dock et gestion des favoris ont eu des reprises distinctes | Composition globale de la page Sites et médias | [Capture post-build synthétique](../sites-favorites-management-2026-10-20/post-build-synthetic-routed/sites-favorites-1919x1018.png) |
| Studio de montage | En-tête, dock, et flux Texte/Audio ont été réorganisés à plusieurs reprises | Refonte page par page de toutes les zones et états du Studio | [Capture native diagnostique](../studio-panel-dock-2026-10-13/post-build-1920x1080/editing-studio.png) |
| HyperFrames Studio | Destination WebView intégrée et commandes natives ajoutées | Interface métier servie par HyperFrames; elle reste une application web distincte | [Capture native avant correction des flèches](../hyperframes-studio-controls-2026-10-22/references/post-build-before-ascii-fix-1280x820.png) |

## Écrans déjà refondus, exclus de la liste

Les dossiers de projet attestent des refontes implémentées pour **Accueil agents**, **Paramètres**, **Nouvelle production**, **Opérations et résultats**, **Vectoriser une illustration** et **Scripts agents**. **Navigateur** a reçu une refonte majeure de l’hébergement et de la navigation native. **Nettoyage voix off** a maintenant une nouvelle composition dans le code source, mais attend encore une compilation et une capture native post-build.

Le rail, la barre partagée et certains raccourcis ont aussi évolué. Ces changements de chrome ne valent pas refonte d’écran métier et ne font pas sortir les pages Projets/Import de la liste ci-dessus.

## Planches de preuves visuelles

- [Modules sans refonte — planche 1/2](modules-no-redesign-1-2026-10-22.png)
- [Modules sans refonte — planche 2/2](modules-no-redesign-2-2026-10-22.png)
- [Destinations principales et références](primary-screens-no-redesign-2026-10-22.png)
- [Écrans repris partiellement](partially-redesigned-screens-2026-10-22.png)
- [Script reproductible des planches](render_evidence_sheets.mjs)

Les planches ne retouchent pas les captures source; elles les réduisent et les légendent pour établir la liste. Les états actifs marqués dans ces captures proviennent des profils synthétiques des diagnostics et ne sont pas des données de production.
