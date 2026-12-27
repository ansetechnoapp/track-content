# Identité des projets de production et liaison CapCut

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Identité et liaison des projets de production / CapCut

### Vocabulaire exact

- Un **projet de production** est un dossier numérique de `project/`, projeté dans la bibliothèque Desktop. Son `Info.md` porte le titre, le `projectId` (forme `projet-<uuid>`), l’état d’archive et, s’il y en a une, la liaison CapCut. La base web D1 qui le décrivait a été retirée le 27 décembre 2026.
- Les fichiers de données écrivent « projet Studio » et « Identifiant Studio (`projectId`) » : c’est un **libellé historique** de `Info.md`, d’`Index.md` et de l’analyse Rust qui les lit (`project_registry_sync.rs`, `dossiers.rs`). Il désigne le projet de production ci-dessus, jamais le Studio de montage. Ce libellé est un format de données : ne pas le renommer.
- Un **projet CapCut** est un projet local réel de CapCut Desktop contenant sa timeline, ses pistes, ses médias et un identifiant technique `draftId`.
- Un **projet CapCut sélectionné** est le projet CapCut local explicitement choisi par l’utilisateur pour l’opération en cours. Sa sélection ne crée pas de liaison avec un projet de production.
- Un **projet de production actif** est le projet actuellement ouvert dans Track Content et qui reçoit les associations et les données de travail de l’interface.
- Une **liaison projet / CapCut** (libellé des données : « liaison Studio / CapCut ») est une association persistante entre un seul `projectId` et un seul `draftId`. Elle ne copie, ne déplace et ne modifie pas automatiquement le projet CapCut.

### Unicité obligatoire

- Un projet de production peut être lié à un seul projet CapCut au maximum.
- Un projet CapCut peut être lié à un seul projet de production au maximum.
- Toute tentative qui viole cette unicité doit être refusée avant la sauvegarde.

### Correspondance exacte des titres

- Une liaison n’est autorisée que si le titre ou l’appellation du projet de production et celui du projet CapCut sont exactement identiques.
- Ne jamais utiliser un titre similaire, un chemin, une durée, un identifiant seul ou une autre approximation pour établir la correspondance.
- Aucun renommage automatique ne doit contourner cette règle.
- Si les titres diffèrent, bloquer la liaison jusqu’à une correction explicite du titre.

Cette section n’énonce que l’invariant. La procédure de rapprochement — inventaire préalable, attribution des dossiers historiques, cas bloquants, reprise d’une liaison partielle — appartient à `project/AGENTS.md` § « Identité, liaison et rapprochement ».
