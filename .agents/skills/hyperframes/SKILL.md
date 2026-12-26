---
name: hyperframes
description: >
  Entrée vidéo locale de Track Content : reprendre le contexte de production,
  consulter la méthode motion-design et router vers le contrat du moteur officiel.
  Utiliser pour création, édition, animation, rendu ou revue de vidéo; conserver
  les références HyperFrames pour l'inspection des réalisations historiques.
metadata:
  source: track-content-repo
---

# Entrée vidéo Track Content

Ce point d'entrée local route les agents vers les autorités du dépôt. Il remplace l'ancien routage générique qui installait des workflows HyperFrames pour chaque nouvelle vidéo. Les références historiques de ce dossier sont conservées pour comprendre les compositions existantes; elles ne décrivent pas le moteur officiel actuel.

## Lire selon la demande

| Demande | Lecture et action |
|---|---|
| Nouvelle vidéo ou nouvelle composition graphique | Lire [Vidéo et médias](../../../memory/agents/03-video-capcut-medias.md), le [contrat du moteur officiel](../../../memory/agents/08-remotion-hyperframes.md) et [Motion design](../../../memory/agents/11-motion-design.md); reprendre le brief et les validations existantes, puis appliquer le [skill motion-design](../motion-design/SKILL.md) pour les scènes graphiques |
| Correction de motion design | Lire [motion-design](../motion-design/SKILL.md) et sa référence Critique visuelle; garder le périmètre demandé et les décisions déjà valides |
| Continuer des découpes sur une timeline native depuis les exemples de l’utilisateur | Lire le [parcours agent-first de découpe Studio](../../../native/track-content-desktop/docs/agent-first/timeline-cutting-workflow.md) et le [contrat CLI natif](../../../native/track-content-desktop/docs/agent-first-cli.md#construire-une-composition-dans-timeline); analyser les images et le son avant de choisir les frontières, puis grouper les splits avec contrôle de révision |
| Inspection, diagnostic, rendu ou migration d'une composition historique | Lire [08 — moteur et historique](../../../memory/agents/08-remotion-hyperframes.md), puis le [guide d'exécution courant](../../../tools/video-production/README.md); utiliser les références legacy seulement pour le contrat historique effectivement présent |
| Réutilisation d'un template ou playbook du Studio | Suivre « Utiliser les TemplateManifest du Studio » ci-dessous avant l'application |
| Montage, voix, médias ou capture sans création de scène graphique | Lire [03 — vidéo et médias](../../../memory/agents/03-video-capcut-medias.md) et les guides propriétaires vers lesquels il route |
| Mouvement de l'interface native du logiciel | Lire [native-ui-ux-motion](../native-ui-ux-motion/SKILL.md) |
| Dépôt d’aperçus ou de rendus pour validation | Lire [07 — collaboration et navigateur autorisé](../../../memory/agents/07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé), puis le [guide vidéo](../../../tools/video-production/README.md); préparer et publier soi-même les propositions dans le Studio ouvert |
| Présentation comme livrable, sans vidéo demandée | Utiliser le workflow de présentation disponible, selon le format demandé |

## Reprendre le contexte

Avant de travailler sur un dossier de production, suivre [project/AGENTS.md](../../../project/AGENTS.md) et [project/Index.md](../../../project/Index.md). Pour les faits et limites déjà observés, chercher le sujet dans [memory/index.md](../../../memory/index.md), puis lire les notes trouvées.

Un brief ou storyboard existant sert de point de reprise. Une correction précise ne déclenche pas un nouvel entretien complet. Une question sur une réalisation demande une réponse et une analyse; elle ne constitue pas automatiquement une demande de modification.

Le choix du moteur se lit dans le fichier 08, pas dans le nom historique de ce skill, celui d'un outil, un manifeste ancien ou un exemple de référence. Le guide d'exécution et le registre des scripts définissent les commandes réellement supportées.

## Utiliser les TemplateManifest du Studio

Quand un template ou un playbook existant convient au brief, l’agent appelle `editing-studio template list`, puis `editing-studio template show <template-id>` pour le choix retenu. Il vérifie `linked_skill_verification.status`, lit `linked_skill.markdown` et `linked_skill.rules`, puis examine `reference_source.record` séparément de `board`. Il ouvre `board.local_path` ou une URL de `board.urls` au timecode indiqué par `board_focus`. Pour un playbook, il lit aussi chaque manifeste de scène et respecte les versions référencées. Il appelle `editing-studio template apply` seulement après cette lecture. L’application ne charge pas elle-même le skill; en cas de skill, de source ou de planche manquant ou non vérifié, l’agent le signale et ne prétend pas avoir comparé la référence.

Dans **Studio → Texte & audio**, HyperFrames est une cible explicite de composition, chargée depuis le runtime Desktop épinglé à 0.8.41. Lire le contrat Studio décrit dans [08 — moteur et historique](../../../memory/agents/08-remotion-hyperframes.md) avant d’activer cette cible. L’adaptateur refuse les fonctions qu’il ne sait pas préserver; il ne remplace jamais un rendu demandé par PixiJS. Le smoke synthétique du runtime installé passe; la qualification d’une composition représentative et la revue visuelle native restent distinctes et ouvertes.

## Portée des références conservées

Les fichiers `references/brief-format.md`, `storyboard-format.md` et `review-loop.md` peuvent éclairer des documents historiques. Les routes, procédures d'installation, workers et contrats HTML contenus dans les autres références sont des traces du workflow HyperFrames. Pour une nouvelle direction artistique ou une revue de qualité, charger les références de motion-design.

Cette entrée n'installe ni ne met à jour de framework par défaut. Les demandes explicites sur une source historique suivent les règles de migration et les validations du fichier 08.
