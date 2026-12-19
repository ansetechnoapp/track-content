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
