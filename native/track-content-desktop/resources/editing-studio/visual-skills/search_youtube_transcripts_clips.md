# Recherche YouTube, Transcriptions & Extraits (`search_youtube_transcripts_clips`)

## Objectif & périmètre

Ce skill encadre la recherche de vidéos YouTube, la lecture de leurs métadonnées et transcriptions minutées, ainsi que la gestion stricte des droits : distinction entre vidéos `CC BY` (réutilisables avec crédit) et vidéos `reference_only` (analyse/citation uniquement, jamais de réupload brut).

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio copyright audit --project <id> --composition <id>
```

## Procédure étape par étape

1. **Rechercher et lire la transcription** : identifier la vidéo source et relever les timecodes exacts du passage utile via sa transcription horodatée.
2. **Vérifier la licence avant tout téléchargement** :
   - Si licence `CC BY` : l'extrait court peut être importé avec attribution obligatoire en description et à l'écran.
   - Si licence standard YouTube (`reference_only`) : ne pas télécharger pour réutilisation brute ; utiliser uniquement comme source factuelle ou capture de citation commentée si strictement justifié.
3. **Découper uniquement la fenêtre utile** (3 à 6 secondes) dans `medias/<folderId>/01_sources/` et renseigner la source dans le manifeste.
4. **Auditer avant export** : exécuter `editing-studio copyright audit` pour confirmer `blocker_count == 0`.

## Pièges à éviter & critères de vérification

- **Ne jamais réutiliser un extrait standard YouTube sans transformation ni base légale** : risque immédiat de claim Content ID ou strike.
- **Critère de validation** : licence vérifiée, attribution préparée si `CC BY`, `copyright audit` sans bloqueur.
