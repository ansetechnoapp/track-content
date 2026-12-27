---
type: dashboard
project: track-content
status: active
budget: 0 EUR
tags:
  - projet/track-content
  - pilotage
---

# Track Content — espace de pilotage

> [!info] Rôle de cette note
> Ce vault Obsidian est le carnet de bord local du projet. Le code, les médias et les environnements restent dans le même dossier ; Obsidian sert à écrire, relier et retrouver les décisions.

## Démarrage rapide

- [[project/espace-editorial/00_PILOTAGE/Inbox|Inbox]] — déposer une idée ou une décision non classée.
- [[project/espace-editorial/00_PILOTAGE/Plan - Remotion et veille créateurs|Plan Remotion et veille créateurs]] — suivre l’apprentissage et la veille.
- [[project/espace-editorial/00_PILOTAGE/Workflow éditorial|Workflow éditorial]] — faire passer une idée jusqu’à la publication.
- [[project/espace-editorial/00_PILOTAGE/V3 - Arbre de pensée de contenu - Cadrage CTO|Cadrage V3 — arbre de pensée]] — relier pensées, sources, chaînes, variantes et apprentissages.
- [[project/espace-editorial/01_IDEES/README - Idées|Idées]] — transformer une observation en sujet original.
- [[project/espace-editorial/02_SCRIPTS/README - Scripts|Scripts]] — préparer les scripts courts et narrations.
- [[project/espace-editorial/03_RECHERCHE/README - Recherche|Recherche]] — conserver les sources, angles et analyses.
- [Index des productions](../../Index.md) — dossiers de production liés Studio/CapCut (montage, exports, publication).

## Documents de référence du dépôt

- [README du dépôt](../../../README.md)
- [Index des dossiers et workflows actifs](../../../docs/INDEX.md)
- [Consignes du dépôt](../../../AGENTS.md)
- [Consignes des dossiers de production](../../AGENTS.md)
- [Index Studio/CapCut](../../Index.md)
- [Mémoire opérationnelle](../../../memory/index.md)
- [Guide actuel de production vidéo CapCut](../../../tools/video-production/README.md)
- [Inventaire technique historique de la machine](../../../docs/OUTILS_VIDEO_OPEN_SOURCE.md)
- [Documents historiques archivés](../../../docs/archive/README.md)

## Règles du projet

- Budget : **0 €**. Aucun abonnement, aucune carte bancaire, aucun achat.
- Utiliser des images, sons et musiques dont la licence autorise l’usage prévu.
- S’inspirer des références sans republier la vidéo d’un autre créateur.
- Sur cette machine, privilégier le montage vertical 1080p simple et les traitements locaux légers.
- Pour l’image-vers-vidéo, tester uniquement les offres gratuites documentées et arrêter si un paiement est demandé.
- Obsidian documente et relie le travail ; l’application conserve les données structurées ; CapCut réalise le montage final.

## Prochaine action

1. Créer une fiche dans [[project/espace-editorial/_templates/Template - Arbre de pensée contenu|l’arbre de pensée]] à partir d’une observation ou d’une pensée brute.
2. La transformer en script avec [[project/espace-editorial/_templates/Template - Script|le modèle de script]].
3. Préparer la production dans [le dossier de production lié](../../Index.md) une fois le titre exact et la paire Studio/CapCut confirmés.
4. Publier depuis le brouillon CapCut lié au dossier de production; vérifier la licence de toute musique avant publication.

## Commandes utiles

```text
pnpm run dev          # lancer l’application locale
pnpm run project:dossiers -- audit  # auditer les dossiers quand les services locaux répondent
pnpm run agent:scripts # consulter les scripts réutilisables
pnpm run typecheck    # vérifier les types TypeScript
```
