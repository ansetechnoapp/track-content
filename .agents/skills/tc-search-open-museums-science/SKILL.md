---
name: tc-search-open-museums-science
description: "Interroge sans clé API les collections CC0 et domaine public de la NASA, The Met Museum (v1.1), Art Institute of Chicago (IIIF) et Openverse. Utiliser quand : Espace, astrophysique, histoire de l'art, gravures anciennes, architecture classique ou recherche CC0 multi-collections."
metadata:
source: track-content-desktop
section: visual_research
skill_id: search_open_museums_science
entry_command: "editing-studio script-visuals check"
---

# Musées & NASA (CC0)

## Intention

Fournir des gravures, tableaux anciens, images spatiales, lancements et photos CC0 sans filigrane ni inscription.

## Quand l'utiliser

Espace, astrophysique, histoire de l'art, gravures anciennes, architecture classique ou recherche CC0 multi-collections.

## Quand ne pas l'utiliser

Ne pas utiliser pour des icônes vectorielles UI (utiliser search_svg_vectors_icons).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research search_open_museums_science
```

## Consigne agent

Applique le skill 'Musées & NASA (CC0)' : lis .agents/skills/search-open-museums-science/SKILL.md. Interroge node tools/media-archive-search.mjs --provider nasa|met-museum|art-institute-chicago (ou pnpm run video:openverse-search) pour sélectionner un actif CC0/domaine public vérifié, puis télécharge le fichier réel dans medias/<folderId>/01_sources/ via video:media-research --acquire.

## Procédure détaillée

# Recherche Musées Ouverts & NASA (`search_open_museums_science`)

## Objectif & périmètre

Ce skill permet de rechercher et d'acquérir des médias CC0 et domaine public depuis les APIs sans clé de la NASA, du Met Museum (v1.1), de l'Art Institute of Chicago et d'Openverse. Il fournit des visuels scientifiques, spatiaux et artistiques haute résolution sans risque de droit d'auteur.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
```

## Procédure étape par étape

1. **Interroger l'API adaptée au sujet** :
   - Espace, astronomie, ingénierie → NASA Image and Video Library (`images-api.nasa.gov`).
   - Histoire de l'art, gravures, tableaux → The Met (`isPublicDomain == true`) ou Art Institute of Chicago (`is_public_domain == true`).
   - Sciences et culture générale → Openverse filtré sur `cc0` / `pdm`.
2. **Vérifier le statut CC0 / Domaine Public** : confirmer que l'œuvre est libre de droits dans les métadonnées retournées par l'API.
3. **Télécharger en haute résolution** dans `medias/<folderId>/01_sources/` et animer l'image (Ken Burns / parallaxe / calque) pour éviter toute image fixe prolongée.
4. **Valider et transférer** : exécuter `editing-studio script-visuals check` puis `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Ne jamais laisser une image de musée fixe plus de 4 secondes** : appliquer un mouvement de caméra ou une composition 2.5D.
- **Critère de validation** : statut `CC0` ou `Public Domain` confirmé, haute résolution, mouvement appliqué.
