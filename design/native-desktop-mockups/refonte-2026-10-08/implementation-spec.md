# Refonte complète des interfaces — 8 octobre 2026

> **État : gate suspendu.** La première génération ci-dessous est une exploration graphique conservée, mais rejetée comme référence d’implémentation après comparaison avec les captures et les propriétaires réels. Plusieurs états et contrôles ne correspondent pas au code. Voir l’[audit de comparaison](COMPARISON-AUDIT.md). Aucune modification d’interface native ne doit commencer avant la reprise fidèle de toutes les maquettes.

## Décision de conception

La demande porte sur l’ensemble des surfaces frontend du logiciel : l’atelier natif Rust/egui et l’espace web `/tools` intégré par WebView2. Les deux surfaces gardent leur modèle métier et leurs données; elles reçoivent des architectures visuelles distinctes. `/studio` reste hors périmètre, conformément à la décision du dépôt qui le marque comme surface échouée.

La direction est un **atelier de production** : chrome compact et lisible, navigation sombre, surface de travail claire, hiérarchie typographique sobre et accent vert minéral. Les écrans métier abandonnent les pages uniformes empilées. Chaque outil présente sa tâche sous forme adaptée : revue de segments, planche de captures, écoute comparative, vérification source/copie, comparaison A/B, composition, classification ou orchestration.

Le shell natif conserve les menus `Fichier`, `Modifier`, `Affichage`, `Aide`, les trois accès de rail `Accueil agents`, `Projets`, `Paramètres`, les onglets de travail et les commandes du terminal. Selon la correction visuelle demandée le 8 octobre, le groupe `Travail` est déplacé sous ces trois accès dans le rail; les six destinations gardent leur libellé français complet dans leur infobulle accessible. Le panneau textuel adjacent est libéré pour montrer le catalogue des 18 modules et des deux ressources. Le contexte projet demeure visible et consultable. L’espace `/tools` emploie un bandeau de projet et une navigation par mission qui n’empruntent pas le shell natif.

## Livrables de maquette

- [Galerie native et web](GALLERY.md)
- Images SVG éditables et leur rendu PNG dans `native/` et `web/`.
- Captures de référence prises sur le binaire de diagnostic courant dans `observations/`.
- Générateur déterministe des maquettes : [generate_gallery.py](generate_gallery.py).

Les rendus sont des maquettes d’interface, pas des captures d’une application implémentée. Chaque état de démonstration est signalé; les projets, fichiers, exécutions, résultats, pourcentages, services et médias ne sont pas simulés comme des données réelles. Aucun chat IA, timeline d’éditeur, module, réglage ou destination métier n’est ajouté.

## Périmètre vérifié

Le registre `Screen` expose Accueil, Paramètres, Outils web, Sites, Nouvelle production, Opérations et résultats, Projets, Module, Ressource Stickman et Import. Le routeur répartit les modules entre leurs propriétaires UI natifs; les deux vues Stickman sont des états détaillés de Ressource Stickman. La galerie ajoute deux états de `/tools` dans l’hôte natif et trois états partagés (précontrôle bloquant, opération, aperçu d’artefact).

| Surface | Écrans maquetés | Source de vérité |
|---|---:|---|
| Destinations natives et états de shell | 13 | `src/app.rs`, `app/shell_ui.rs`, `app/workspace_screens_ui.rs`, `app/production_ui.rs` |
| Modules natifs | 18 | `app/module_router.rs`, `tool_catalog.rs` et propriétaires `app/*_ui.rs` |
| États natifs additionnels | 3 | `app/production_ui.rs`, `app/artifact_preview_ui.rs`, `app/shell_ui.rs` |
| Tableau de bord `/tools` | 2 états | `app/components/studio-tools-dashboard.tsx` |
| Outils web `/tools` | 19 routes | `app/domain/tool-catalog.ts`, `app/components/studio-shell-configuration.tsx` et composants de chaque route |
| États web | 5 | `app/components/unified-studio-shell.tsx`, `app/components/studio-tools-dashboard.tsx`, panneaux résultats/opérations/santé |

## Composition des destinations natives

La navigation, le projet actif et le contexte du navigateur restent globaux. L’écran central ci-dessous change de structure en fonction du travail à accomplir; ce n’est pas un thème appliqué à la page courante.

| Destination / état | Composition proposée | Commandes et données à garder |
|---|---|---|
| Accueil agents | Prochain pas projet, plans/tâches, exécutions, reprises | Créer un plan agent, projets/import, exécutions, ressources Stickman, actualisation; états vides réels |
| Projets | Liste du registre puis archives, création avec vérification avant confirmation | Titre exact, synchronisation, projectId, statut de liaison, ouvrir/activer/archiver suivant état |
| Importer les projets | Deux parcours distincts, chacun en lecture seule puis aperçu/reçu | Base D1, empreinte, conflits/liaisons, confirmation; export navigateur, aperçu, reçu/copier |
| Nouvelle production | Parcours de cadrage ordonné profil → projet → résultat attendu → sources | Profils réels, champs exigés, descriptions et `Construire et enregistrer le plan`; revue du plan après création |
| Opérations et résultats | Filtres/listes à gauche et détail/reçu/artefacts à droite | Statut, annulation/reprise si supportée, chemin contrôlé, erreur, copie/ouverture |
| Sites et médias | WebView dominante, panneau médias distinct et résultats/favoris | URL/navigateur, recherche fournisseur, média, aperçu, téléchargement, opérations existantes |
| Outils web | Zone `/tools` dominante, barre de mode et panneau Terminal séparé | Chargement, actualisation/rechargement, attente, récupération, profil Tools, commandes du terminal |
| Paramètres | Sections réglages avec groupes explicites et aperçu des préférences | Clair/Sombre/Automatique, Standard/Compact, panneaux, position Terminal, IDs, chemin, version |
| Ressource Stickman | Catalogue de ressources puis lecteur/export ou aperçu de modèle selon sélection | Les deux identifiants existants, commandes de lecture/export, chemins et ressources réelles |
| Précontrôle bloquant | Raisons bloquantes séparées de l’action et de la prochaine correction | Texte exact du moteur; aucune action destructive activable avant correction |
| Opération en cours | Statut, phase communiquée par l’opération, journal et annulation si prise en charge | Aucune progression numérique inventée; état et reçus du run restent la source de vérité |
| Prévisualisation d’artefact | Lecteur adapté au média, métadonnées et actions dans une bande dédiée | Image/vidéo/audio, chemin, copie/ouverture, erreurs de lecture et fermeture |

## Compositions métier par module

Les 18 images de module sont toutes visibles dans la [galerie](GALLERY.md). Ces modèles décrivent une disposition propre à la mission; les contrôles sont relus contre le propriétaire avant transposition.

| Famille de travail | Modules | Structure de la maquette |
|---|---|---|
| Transcription | Paroles et transcription | Source CapCut, segments à relire, réglages de sensibilité et switches, précontrôle et rapport |
| Analyse visuelle | Capture vidéo source | Grande prévisualisation à gauche, intervalle/mode/densité à droite, planches et brief en dessous |
| Voix et audio | Nettoyage voix off, Pipeline audio Audacity | Source, écoute comparative, variantes et approbation avant écriture/export |
| Contrôle CapCut | Transitions CapCut, Convertir les légendes CapCut, Animation des captures CapCut | Source et copie côte à côte, chaîne de vérification, confirmation explicite |
| Sources vidéo | Assembler Vidéo A + Vidéo B | Deux sources symétriques, ordre/sortie puis précontrôle |
| Animation | Motion, Texte dynamique, Quiz vidéo | Prévisualisation au centre, structure/édition dédiée au type de composition |
| Sorties multiples | Variations visuelles, Compilation rapide | Sources/ordre, comparaison de sorties puis publication locale |
| Composition et illustration | HyperFrames, Vectoriser une illustration | Aperçu large, structure et options dans un panneau propre à la composition |
| Orchestration | Scripts agents | File de tâches, détail d’un run et journal de sortie |
| Dossiers et prompts | Dossiers et prompts | Plan/tâches, lecture d’un prompt, copie fidèle et notes locales |
| Provenance média | Classification des médias | Tableau de provenance/traitements puis détail du média sélectionné |

Le catalogue web comprend en plus `Motion HyperFrames` (`motion-hyperframes`). Il garde la route web prévue dans `/tools`; aucune carte ou route native de même nom n’est créée.

## `/tools` : tableau de bord et compositions métier

Le tableau de bord distingue l’état sans projet (lier/créer puis choisir une mission) de l’état prêt (projet lié, actions rapides, opérations, santé, résultats et accès aux 19 outils). Les groupes Analyzer, Audio, Construire, Différencier, Assembler, Dossiers/automatisation et Contrôler CapCut contiennent l’ensemble des outils catalogués.

Les routes `/tools` suivent les mêmes archétypes métier que les pages natives, mais gardent leur propre shell web et leurs composants React. La galerie détaille chaque route : les outils de voix affichent écoute/variantes, les outils CapCut séparent source et copie, `comparison` compare A/B, `scripts` sépare file/détail/journal, `dossiers` sépare plan/prompt/notes et `media` utilise une table de provenance. Les autres outils disposent d’un aperçu et d’une structure propre au type de sortie.

Les états WebView natifs et web sont traités à part : chargement, récupération qui préserve le profil persistant, terminal, opération, résultat et lecteurs d’artefacts. Ces transitions doivent conserver les gardes de sortie et les protections de brouillon déjà câblées.

## Inventaire des modules natifs

Les identifiants et intitulés ci-dessous proviennent du catalogue et du routeur natifs. La galerie montre une composition distincte par mission; les états exposés, chaînes d’erreur, sorties et commandes existantes restent propriétaires de leurs écrans actuels.

| ID | Intitulé français | Maquette |
|---|---|---|
| `speech` | Paroles et transcription | [PNG](native/module-speech.png) · [SVG](native/module-speech.svg) |
| `captures` | Capture vidéo source | [PNG](native/module-captures.png) · [SVG](native/module-captures.svg) |
| `voice` | Nettoyage voix off | [PNG](native/module-voice.png) · [SVG](native/module-voice.svg) |
| `audio` | Pipeline audio Audacity | [PNG](native/module-audio.png) · [SVG](native/module-audio.svg) |
| `capcut` | Transitions CapCut | [PNG](native/module-capcut.png) · [SVG](native/module-capcut.svg) |
| `reuse` | Convertir les légendes CapCut | [PNG](native/module-reuse.png) · [SVG](native/module-reuse.svg) |
| `comparison` | Assembler Vidéo A + Vidéo B | [PNG](native/module-comparison.png) · [SVG](native/module-comparison.svg) |
| `motion` | Motion | [PNG](native/module-motion.png) · [SVG](native/module-motion.svg) |
| `dynamic-text` | Texte dynamique | [PNG](native/module-dynamic-text.png) · [SVG](native/module-dynamic-text.svg) |
| `quiz-video` | Quiz vidéo | [PNG](native/module-quiz-video.png) · [SVG](native/module-quiz-video.svg) |
| `frame-animation` | Animation des captures CapCut | [PNG](native/module-frame-animation.png) · [SVG](native/module-frame-animation.svg) |
| `visual-variation` | Variations visuelles | [PNG](native/module-visual-variation.png) · [SVG](native/module-visual-variation.svg) |
| `compilation` | Compilation rapide | [PNG](native/module-compilation.png) · [SVG](native/module-compilation.svg) |
| `hyperframes` | HyperFrames | [PNG](native/module-hyperframes.png) · [SVG](native/module-hyperframes.svg) |
| `vectorize` | Vectoriser une illustration | [PNG](native/module-vectorize.png) · [SVG](native/module-vectorize.svg) |
| `scripts` | Scripts agents | [PNG](native/module-scripts.png) · [SVG](native/module-scripts.svg) |
| `dossiers` | Dossiers et prompts | [PNG](native/module-dossiers.png) · [SVG](native/module-dossiers.svg) |
| `media` | Classification des médias | [PNG](native/module-media.png) · [SVG](native/module-media.svg) |

`motion-hyperframes` appartient au catalogue web `/tools`; il ne constitue pas un module natif et n’est donc pas présenté comme tel.

## Principes d’implémentation

1. Réutiliser les états, commandes, formats de reçus, autorisations et validations des propriétaires existants; déplacer leur présentation sans déplacer les moteurs ni les autorités métier.
2. Garder chaque module dans son propriétaire UI. Le shell configure la navigation, l’espace de travail et les zones de contexte; il ne devient pas un nouveau fichier fourre-tout.
3. Ne jamais masquer un blocage, une erreur, une confirmation ou une limite d’adaptateur existante. La vue source et la copie CapCut gardent des noms et des décisions distincts.
4. Conserver les raccourcis, actions, états de chargement/récupération, menus, onglets, terminal, navigateur intégré, consultations d’artefacts et préférences de panneaux.
5. Rendre le contexte et les panneaux secondaires adaptatifs : à largeur réduite, le panneau de contexte se replie dans une vue explicitement ouvrable; les champs et actions restent accessibles. Ne supprimer aucune action dans la mise en page compacte.
6. Garder une interface clavier exploitable, un focus visible, des libellés accessibles et un contraste suffisant. Les changements d’écran sont immédiats; ne pas ajouter d’animation décorative.
7. Limiter les changements web à la surface demandée `/tools` et son intégration native; ne pas relancer `/studio`.

## Évidence visuelle de départ

Les captures `*-current.png` sont des diagnostics du build courant dans le profil temporaire isolé prévu par `gui-diagnostics`. Elles documentent la présentation actuelle, non la parité fonctionnelle complète. Les captures couvrent l’accueil, la préparation de production, Sites et médias, Paroles et transcription et la récupération WebView `/tools`.

## Limites de ces maquettes

Les listes de réglages et les aperçus vides servent à exposer la hiérarchie et l’organisation. Le comportement exact reste celui de chaque écran propriétaire. Avant tout codage UI, les commandes visibles dans chaque composant seront comparées à sa source; une maquette ne valide ni une action métier ni une synchronisation de projet. Les seules données décoratives sont explicitement marquées comme synthétiques, et aucun indicateur d’activité ou de progression n’est inventé.
