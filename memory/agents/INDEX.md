# Consignes permanentes classées par thème

Ce dossier rassemble les consignes transversales qui étaient développées dans le `AGENTS.md` de la racine. Les comptes rendus datés restent dans les dossiers `memory/YYYY-MM-DD/`; ils documentent des faits et des incidents, pas les règles en vigueur.

## Répartition des sujets

| Sujet | Fichier de référence | À consulter pour |
|---|---|---|
| Conduite et communication | [01-conduite-communication.md](./01-conduite-communication.md) | Apprentissage, honnêteté, faits observés et communication |
| Budget, espace de travail et automatisation | [02-budget-automatisation.md](./02-budget-automatisation.md) | Coûts, vitesse d’exécution et puissance maximale de compilation (Cargo/builds), dépôt unique, portée des surfaces, scripts et dépendances |
| Modularité du code, tous langages | [09-modularite.md](./09-modularite.md) | Toute modification de code, découpage des responsabilités et suivi des grandes zones restantes |
| CapCut, vidéo et médias | [03-video-capcut-medias.md](./03-video-capcut-medias.md) | Résolution des rendus de travail et du rendu final, animation composée seconde par seconde, montage, voix, ressources, prompts, finition et accès aux livrables |
| Recherche de médias, B-roll et repérage timecodé | [10-recherche-medias-broll.md](./10-recherche-medias-broll.md) | Recherche via Sites, provenance et licences, références YouTube/Clip.Cafe, transcription locale et points de coupe |
| Identité et liaison des projets de production | [04-identite-projets-production.md](./04-identite-projets-production.md) | Vocabulaire, unicité et titre exact pour la liaison CapCut |
| Mémoire et notes | [05-memoire-et-notes.md](./05-memoire-et-notes.md) | Lecture de mémoire, rapports, propriété des règles et notes éditoriales |
| Application web | [06-application-web.md](./06-application-web.md) | React, Redux Toolkit, RTK Query et persistance |
| Logiciel de bureau | [07-logiciel-de-bureau.md](./07-logiciel-de-bureau.md) | Interface unique UI v2 (WebView2 + Svelte 5), doctrine Agent-First, zéro code mort, outils autorisés, flux agents et mesures |
| Moteur vidéo PixiJS/WebGL 2/WebCodecs; migration Canvas 2D et HyperFrames | [08-remotion-hyperframes.md](./08-remotion-hyperframes.md) | Rendu déterministe, qualification GPU, critères de parité et provenance historique |
| Motion design | [11-motion-design.md](./11-motion-design.md) | Toute conception, animation, correction ou revue de scènes vidéo graphiques; méthode et bibliothèque du skill local |
| Échelle créative agents (AE / Illustrator) | [12-echelle-creative-agents.md](./12-echelle-creative-agents.md) | Routage immédiat entre Niveau 1 Natif, Niveau 2 VectorRig/SVG, Niveau 3 CodeMotion (GSAP/Three) et Niveau 4 Externe, sans nouvelle vue Studio |
| Pipeline Script → Vidéo | [13-pipeline-script-vers-video.md](./13-pipeline-script-vers-video.md) | Passage complet d'un long script vers une vidéo montée : actes, beats 2–6 s, routage skills, Flow CEF, règle Zéro image fixe, `script-visuals check` et rendu progressif 144p/240p/360p |

## Autres autorités du dépôt

- Le registre des projets de production, ses audits et ses procédures sont définis dans [project/AGENTS.md](../../project/AGENTS.md) et [project/Index.md](../../project/Index.md).
- Les commandes et options des scripts sont définies dans `tools/agent-script-registry.mjs` et `tools/video-production/README.md`; les consignes native/Desktop et leurs validations restent dans `native/track-content-desktop/docs/`.
- L’analyse de la machine et le catalogue d’outils open source restent dans `OUTILS_VIDEO_OPEN_SOURCE.md`.

Pour chaque tâche, lire les pages « Conduite et communication » et « Budget, espace de travail et automatisation », puis la page thématique applicable. Pour toute tâche de code, appliquer aussi « Modularité du code, tous langages »; suivre les renvois vers les propriétaires spécialisés. Quand une règle doit changer, modifier son fichier de référence et ses pointeurs, sans copier la règle dans un second document.
