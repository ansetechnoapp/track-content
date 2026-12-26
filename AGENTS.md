# Track Content — consignes d’entrée

Ce fichier marque la racine du dépôt et mène aux consignes. Chaque règle complète est dans un seul fichier de [memory/agents/](memory/agents/INDEX.md).

## Interdits (toute tâche)

- Aucune dépense, aucune carte bancaire ([02](memory/agents/02-budget-automatisation.md)).
- Aucune écriture directe dans D1, SQLite Desktop ou CapCut : passer par les commandes du projet ([02](memory/agents/02-budget-automatisation.md)).
- Navigateurs intégrés au logiciel uniquement ([07](memory/agents/07-logiciel-de-bureau.md)).
- `pnpm` uniquement, jamais `npm` ni `bun` ([02](memory/agents/02-budget-automatisation.md)).
- Vidéo : `NativeUnified` et LiveScene, jamais `hyperframes render` ni Remotion ([08](memory/agents/08-remotion-hyperframes.md)).
- Cargo : tous les cœurs, jamais `--jobs 2`, même si un ancien document le demande ([02](memory/agents/02-budget-automatisation.md)).

Des hooks appliquent une partie de ces règles dans Claude Code et Antigravity, pas dans Codex. Un hook muet n’autorise rien.

## Avant d’agir

1. Lire [01 — conduite](memory/agents/01-conduite-communication.md) et [02 — budget et automatisation](memory/agents/02-budget-automatisation.md), puis seulement la ligne du tableau utile à la tâche.
2. Pour CapCut, l’automatisation vidéo ou une erreur déjà vue, chercher le sujet dans `memory/index.md` ([05](memory/agents/05-memoire-et-notes.md)).
3. Utiliser des sous-agents seulement si la tâche se divise en parties indépendantes. Appliquer alors le skill [orchestrateur-multi-agents](C:/Users/kevin/.codex/skills/orchestrateur-multi-agents/SKILL.md).

| Tâche | À lire |
|---|---|
| Code, tous langages | [09](memory/agents/09-modularite.md) |
| Logiciel de bureau, navigateur intégré, CLI des agents | [07](memory/agents/07-logiciel-de-bureau.md) |
| Écrans du logiciel : maquette, interface, animation | [native-ui-ux-motion](.agents/skills/native-ui-ux-motion/SKILL.md) |
| Application web : React, Redux, D1 | [06](memory/agents/06-application-web.md) |
| Script → vidéo complète, 7 étapes | [13](memory/agents/13-pipeline-script-vers-video.md) |
| Montage, CapCut, images, voix, finition | [03](memory/agents/03-video-capcut-medias.md) |
| Motion design | [11](memory/agents/11-motion-design.md) |
| Choix de l’outil créatif, du natif à l’externe | [12](memory/agents/12-echelle-creative-agents.md) |
| Moteur de rendu vidéo | [08](memory/agents/08-remotion-hyperframes.md) |
| Recherche de médias, B-roll, licences | [10](memory/agents/10-recherche-medias-broll.md) |
| Identité d’un projet, dossier `project/`, liaison CapCut | [04](memory/agents/04-identite-projets-production.md), [project/AGENTS.md](project/AGENTS.md), [project/Index.md](project/Index.md) |
| Mémoire, comptes rendus, modification d’une consigne | [05](memory/agents/05-memoire-et-notes.md) |

## Skills du dépôt

| Besoin | Skill |
|---|---|
| Panne du Studio pendant un montage | [studio-montage-depannage](.agents/skills/studio-montage-depannage/SKILL.md) |
| Images Google Flow | [google-flow-images](.agents/skills/google-flow-images/SKILL.md) |
| Retouche d’images GIMP | [gimp-image-treatment](.agents/skills/gimp-image-treatment/SKILL.md) |
| Personnages 2D OpenToonz | [opentoonz-character-animation](.agents/skills/opentoonz-character-animation/SKILL.md) |
| Quiz et titres en clips natifs | [quiz-video-generator](.agents/skills/quiz-video-generator/SKILL.md) |
| Voix Google Gemini, balises expressives | [google-gemini-tts](.agents/skills/google-gemini-tts/SKILL.md), [balises](.agents/skills/tc-domain-voice-and-audio/references/audio_expressive_tags.md) |

- `.agents/skills/tc-domain-*` est généré par `editing-studio skills sync-agent-standard` : lire le `SKILL.md` du domaine, puis la seule fiche utile. Corriger le catalogue du Studio, pas ces fichiers. Les autres skills se modifient directement.
- Pour un montage, `track-content-desktop --compact agent resolve --task "<intention>"` peut proposer la commande et la fiche ([trouver le binaire](native/track-content-desktop/docs/agent-first-cli.md)).
