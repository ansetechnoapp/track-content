# Recherche Films & Archives Internet Archive (`search_internet_archive`)

## Objectif & périmètre

Ce skill permet de rechercher des films du domaine public, des archives Prelinger et des séquences historiques sur Internet Archive, puis d'extraire uniquement des coupes courtes (3 à 6 secondes) avec détection des changements de plans, sans télécharger des fichiers complets inutiles.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
```

## Procédure étape par étape

1. **Cibler les collections libres** : rechercher en priorité dans `prelinger` ou les collections explicitement marquées `Public Domain` / `CC0` sur Internet Archive.
2. **Repérer le timecode exact** : identifier la plage de 3 à 6 secondes pertinente dans la vidéo source et vérifier qu'elle ne contient pas de carton titre parasite.
3. **Extraire une coupe courte propre** : récupérer uniquement le segment utile en MP4/H.264 dans `medias/<folderId>/01_sources/` et noter l'identifiant Archive.org + la licence.
4. **Valider et poser sur la timeline** : exécuter `editing-studio script-visuals check` puis `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Ne pas télécharger un film de 2 Go** pour 4 secondes utiles : extraire uniquement la coupe ciblée.
- **Vérifier le statut domaine public** dans les métadonnées de l'item Archive.org.
- **Critère de validation** : segment de 3–6 s propre, sans saut de plan involontaire, licence vérifiée.
