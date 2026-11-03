# Motion design — consignes communes à tous les agents

## Champ d'application et lecture

Pour toute tâche de conception, animation, correction ou critique de motion design vidéo, lire le [skill local motion-design](../../.agents/skills/motion-design/SKILL.md) avant de proposer une direction ou de modifier une composition. Cette obligation vaut pour tous les agents intervenant dans le dépôt, même lorsque leur environnement ne découvre pas automatiquement les skills. Elle couvre les titres, infographies, interfaces animées, personnages graphiques, overlays et raccords entre scènes.

Le skill contient la méthode de conception et ses références techniques et créatives. Charger les références correspondant à la tâche selon sa table de lecture; ne pas se contenter de son nom ni d'un ancien exemple de rendu.

Pour le mouvement des interfaces du logiciel lui-même, suivre plutôt le [skill native-ui-ux-motion](../../.agents/skills/native-ui-ux-motion/SKILL.md). Une interface mise en scène dans une vidéo relève bien de motion-design.

## Responsabilités

| Besoin | Propriétaire à lire |
|---|---|
| Direction artistique, grammaire de mouvement, recettes de scènes, diagnostic visuel | [motion-design](../../.agents/skills/motion-design/SKILL.md) et ses références |
| Recherche créative et références observées avant une nouvelle direction | [Vidéo — Recherche créative avant conception](./03-video-capcut-medias.md#recherche-créative-avant-conception), puis [Direction artistique §2](../../.agents/skills/motion-design/references/direction-artistique.md#2-rechercher-et-extraire-des-références-utiles) |
| Contrat d’animation composée et couverture de chaque seconde | [Vidéo — Animation composée seconde par seconde](./03-video-capcut-medias.md#animation-composée-seconde-par-seconde) |
| Exigences de finition et passes obligatoires avant livraison | [Vidéo — Finition des petits détails](./03-video-capcut-medias.md#finition-des-petits-détails) |
| Moteur et migrations | [PixiJS/WebGL 2/WebCodecs](./08-remotion-hyperframes.md) |
| Lancement, paramètres et précontrôles des outils | [Guide des commandes vidéo](../../tools/video-production/README.md) et `tools/agent-script-registry.mjs` |
| Identité et documents du dossier de production | [project/AGENTS.md](../../project/AGENTS.md) |

## Critère de travail

« Professionnel », « beau », « premium » ou le nom d'un modèle ne sont pas des spécifications. L'agent les traduit en choix observables avec la méthode du skill : composition, rythme, hiérarchie, typographie, continuité et son. Il conserve le style demandé par l'utilisateur; une recette ne devient pas la signature obligatoire de toutes les productions.

Une lecture des instructions ne prouve aucune expertise acquise. La réussite se juge sur les scènes rendues et les observations consignées, selon la finition définie dans le fichier 03. Une grille remplie par l'auteur n'est pas une approbation utilisateur et ne remplace aucune porte de décision existante.

Dans le Studio Texte & audio, les profils **Léger / Équilibré / Cinématique** bornent le coût du rendu — éléments motion, objets, profondeur typographique et côté court de l’aperçu. Ce sont des garde-fous de performance, pas des évaluations de qualité artistique. Garder l’intention, la lisibilité et le rythme au centre de chaque proposition, puis inspecter les frames et le mix réellement rendus.

Si un défaut revient, enrichir le passage pertinent de la bibliothèque par son diagnostic et sa correction réutilisable; conserver le fait et sa preuve dans la mémoire datée selon [Mémoire et notes](./05-memoire-et-notes.md). Éviter d'accumuler des interdictions universelles à partir d'un seul cas.
