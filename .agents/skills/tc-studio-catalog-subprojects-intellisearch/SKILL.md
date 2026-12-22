---
name: tc-studio-catalog-subprojects-intellisearch
description: "Explore le catalogue multi-domaines, réutilise des sous-projets composés et retrouve des plans similaires cross-projets. Utiliser quand : Au démarrage d'un montage ou lorsqu'un élément récurrent (intro, habillage, séquence type, rush archivé) peut être réutilisé."
metadata:
source: track-content-desktop
section: video_montage
skill_id: studio_catalog_subprojects_intellisearch
entry_command: "editing-studio catalog search"
---

# Catalogue Unifié, Sous-Projets & Intelli-Search

## Intention

Accélérer le montage en réutilisant des briques éprouvées (intros, transitions, SFX, presets) et des séquences d'anciens projets.

## Quand l'utiliser

Au démarrage d'un montage ou lorsqu'un élément récurrent (intro, habillage, séquence type, rush archivé) peut être réutilisé.

## Quand ne pas l'utiliser

Ne pas utiliser pour rechercher de nouveaux médias libres sur Internet (utiliser web_media_research_router).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio catalog search
track-content-desktop --compact editing-studio skills show video_montage studio_catalog_subprojects_intellisearch
```

## Consigne agent

Interroger le catalogue unifié et Intelli-Search pour réutiliser les sous-projets, presets et plans existants avant de recréer de zéro.

## Procédure détaillée

# Catalogue Unifié, Sous-Projets & Intelli-Search (`studio_catalog_subprojects_intellisearch`)

## Objectif & périmètre

Ce skill permet d'exploiter le catalogue unifié multi-domaines (`catalog`), les sous-projets composés réutilisables (`subprojects`) et la recherche sémantique cross-projets (`intelli-search`) pour accélérer la production sans réinventer les briques déjà validées.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio catalog search --query <texte>
track-content-desktop --compact editing-studio catalog favorite --item <item_id>
track-content-desktop --compact editing-studio catalog apply --project <id> --composition <id> --item <item_id>
track-content-desktop --compact editing-studio subprojects list --project <id>
track-content-desktop --compact editing-studio subprojects create --project <id> --composition <id> --name <nom>
track-content-desktop --compact editing-studio subprojects insert --project <id> --composition <id> --subproject <sub_id>
track-content-desktop --compact editing-studio intelli-search query --query <description>
```

## Procédure étape par étape

1. **Explorer le catalogue unifié** : lancer `editing-studio catalog search` pour trouver des presets, transitions, SFX ou habillages déjà disponibles localement.
2. **Rechercher dans l'historique des projets** : utiliser `editing-studio intelli-search query` pour retrouver des plans, séquences ou B-rolls déjà montés dans d'autres projets.
3. **Réutiliser ou créer des sous-projets** : lister les blocs composés via `subprojects list`, insérer une intro/outro/séquence type avec `subprojects insert`, ou sauvegarder un nouveau bloc réutilisable via `subprojects create`.
4. **Marquer les favoris** : épingler les éléments récurrents avec `catalog favorite` pour les retrouver instantanément.

## Pièges à éviter & critères de vérification

- **Ne pas dupliquer un habillage existant** : toujours vérifier le catalogue et les sous-projets avant de construire un nouveau template de zéro.
- **Vérifier les dépendances de médias** lors de l'insertion d'un sous-projet dans une nouvelle composition.
- **Critère de validation** : les éléments insérés sont présents sur la timeline, sans lien cassé ni chevauchement involontaire.
