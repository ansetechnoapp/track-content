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

- [[00_PILOTAGE/Inbox|Inbox]] — déposer une idée ou une décision non classée.
- [[00_PILOTAGE/Plan - Remotion et veille créateurs|Plan Remotion et veille créateurs]] — suivre l’apprentissage et la veille.
- [[00_PILOTAGE/Workflow éditorial|Workflow éditorial]] — faire passer une idée jusqu’à la publication.
- [[00_PILOTAGE/V3 - Arbre de pensée de contenu - Cadrage CTO|Cadrage V3 — arbre de pensée]] — relier pensées, sources, chaînes, variantes et apprentissages.
- [[01_IDEES/README - Idées|Idées]] — transformer une observation en sujet original.
- [[02_SCRIPTS/README - Scripts|Scripts]] — préparer les scripts courts et narrations.
- [[03_RECHERCHE/README - Recherche|Recherche]] — conserver les sources, angles et analyses.
- [[04_PRODUCTION/README - Production|Production]] — suivre les plans, médias et exports.
- [[05_PUBLICATION/README - Publication|Publication]] — contrôler les licences, titres et métadonnées.

## Documents de référence du dépôt

- [[README|README technique]]
- [[ARCHITECTURE|Architecture de l’application]]
- [[CONTENT_METHOD|Méthode de contenu]]
- [[CONTENT_STUDIO|Content Studio]]
- [[OUTILS_VIDEO_OPEN_SOURCE|Outils vidéo open source]]
- [[INTEROPERABILITE_MONTAGE_VIDEO|Interopérabilité du montage vidéo]]
- [[CAPCUT_TIMELINE_AUTOMATION|Automatisation de timeline CapCut]]
- [[OBSIDIAN_SETUP|Rôle et configuration d’Obsidian]]

## Règles du projet

- Budget : **0 €**. Aucun abonnement, aucune carte bancaire, aucun achat.
- Utiliser des images, sons et musiques dont la licence autorise l’usage prévu.
- S’inspirer des références sans republier la vidéo d’un autre créateur.
- Sur cette machine, privilégier le montage vertical 1080p simple et les traitements locaux légers.
- Pour l’image-vers-vidéo, tester uniquement les offres gratuites documentées et arrêter si un paiement est demandé.
- Obsidian documente et relie le travail ; l’application conserve les données structurées ; CapCut réalise le montage final.

## Prochaine action

1. Créer une fiche dans [[_templates/Template - Arbre de pensée contenu|l’arbre de pensée]] à partir d’une observation ou d’une pensée brute.
2. La transformer en script avec [[_templates/Template - Script|le modèle de script]].
3. Préparer la production dans [[04_PRODUCTION/README - Production|Production]].
4. Vérifier les droits puis publier depuis [[05_PUBLICATION/README - Publication|Publication]].

## Commandes utiles

```text
pnpm run dev          # lancer l’application locale
pnpm run video:check  # vérifier les outils vidéo présents
pnpm run typecheck    # vérifier les types TypeScript
pnpm test             # construire puis exécuter les tests
```
