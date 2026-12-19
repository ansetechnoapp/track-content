# Recherche Archives Wikimedia Commons & Wikipedia (`search_wikimedia_archives`)

## Objectif & périmètre

Ce skill permet de rechercher, filtrer par licence libre (CC0, Public Domain, CC BY, CC BY-SA) et acquérir des photographies historiques, cartes géographiques, portraits, schémas et vidéos depuis Wikimedia Commons et Wikipedia/Wikidata sans clé API ni navigateur externe.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
```

## Procédure étape par étape

1. **Rechercher via l'API Wikimedia Commons** : interroger les titres et catégories pertinentes en français et en anglais pour trouver des documents authentiques.
2. **Contrôler strictement la licence** : vérifier les métadonnées `LicenseShortName` et `AttributionRequired`. Accepter uniquement `Public domain`, `CC0`, `CC BY` ou `CC BY-SA` (en préparant la ligne d'attribution si requise). Rejeter tout fichier `Fair use` ou `All rights reserved`.
3. **Télécharger la résolution adaptée** : récupérer la version originale ou une miniature haute définition (>= 1280 px de large) dans `medias/<folderId>/01_sources/`.
4. **Importer dans le projet** : enregistrer les métadonnées et lancer `editing-studio script-visuals check` avant `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Ne jamais prendre une image Wikipedia marquée Fair Use** : elle est bloquante pour la monétisation YPP.
- **Conserver l'auteur et la licence** pour les crédits en description si `CC BY` / `CC BY-SA`.
- **Critère de validation** : licence libre vérifiée, résolution >= 1280 px, fichier local intègre.
