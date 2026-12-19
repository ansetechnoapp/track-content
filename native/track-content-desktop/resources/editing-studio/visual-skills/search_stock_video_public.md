# Recherche Stock Vidéo & B-Roll Public (`search_stock_video_public`)

## Objectif & périmètre

Ce skill permet de rechercher, filtrer et télécharger des B-rolls vidéo et photos libres de droits depuis Pexels, Pixabay, Mixkit et Coverr via le navigateur CEF intégré (`chrome_sites`) ou les adaptateurs natifs sans clé payante, puis de les importer proprement dans le hub média.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
```

## Procédure étape par étape

1. **Formuler des requêtes ciblées en anglais** : traduire l'intention du beat en 2 à 3 mots-clés concrets (ex. `server room dark`, `typing laptop closeup`) pour maximiser la pertinence sur Pexels/Pixabay/Mixkit/Coverr.
2. **Filtrer le format et la durée** : privilégier les rushs 1080p/4K au ratio 16:9 (ou 9:16 pour Shorts) d'une durée utile d'au moins 3 secondes, sans filigrane ni texte incrusté.
3. **Télécharger dans le hub média** : enregistrer le fichier localement dans `medias/<folderId>/01_sources/`, noter l'URL source, l'auteur et la licence libre.
4. **Valider et transférer** : vérifier la couverture avec `editing-studio script-visuals check`, puis poser les B-rolls sur la timeline via `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Ne jamais utiliser de navigateur externe** : passer uniquement par les adaptateurs natifs ou le CEF intégré.
- **Éviter les B-rolls génériques répétitifs** : ne pas réutiliser deux fois le même plan dans un épisode.
- **Critère de validation** : fichier vidéo local lisible, sans watermark, licence libre vérifiée.
