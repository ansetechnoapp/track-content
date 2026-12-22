# Routeur de Recherche Média & Visuels (`web_media_research_router`)

## Objectif & périmètre

Ce skill orchestre la recherche visuelle d'un script ou d'un passage vidéo. Il découpe la narration en beats visuels de 3 à 6 secondes, sélectionne la famille de sources la plus pertinente (Stock vidéo, Wikimedia Commons, Internet Archive, Musées/NASA, icônes SVG Iconify, ou YouTube/Presse) et applique les règles anti-répétition avant d'importer les fichiers réels dans le hub média du projet.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
track-content-desktop --compact sites submit <request.json> --execute-now
pnpm run video:scene-media --project-id <projet-... | folderId> --query "<action sujet cadrage>" [--role b_roll|a_roll] [--prefer video|image] [--duration-sec 5]
pnpm run video:scene-media --project-id <projet-... | folderId> --scenes-file <scenes.json | shot-list.v1.json> [--batch-name <nom>]
```

## Acquisition par lot (`video.scene-media-acquire`)

`pnpm run video:scene-media` enchaîne Pixabay (via `sites submit --execute-now`, clé gardée dans le Keyring), les archives publiques, la découpe, le contrôle visuel et les crédits. Une `shot-list.v1.json` du Directeur Visuel est lue telle quelle : seuls les plans `video_broll` et `reuse_archive` sont acquis (2 à 12 s).

Une URL externe directe (`sourceUrl`) est refusée sans licence vérifiée : fournir `licenseName` et `licenseUrl`, ou `useYtdlp` sur une source CC BY (NC, ND et SA refusées). Les scènes refusées figurent dans `unresolved` avec leur motif.

## Procédure étape par étape

1. **Découper le script en beats** : identifier chaque unité narrative de 3 à 6 secondes et définir le besoin visuel exact (preuve documentaire, B-roll d'ambiance, schéma vectoriel, archive historique).
2. **Router vers la bonne source** :
   - Ambiance/action moderne → `search_stock_video_public` (Pexels, Pixabay, Mixkit, Coverr).
   - Faits, cartes, portraits, schémas → `search_wikimedia_archives`.
   - Films historiques ou domaine public → `search_internet_archive`.
   - Espace, sciences, œuvres d'art CC0 → `search_open_museums_science`.
   - Pictogrammes et logos vectoriels → `search_svg_vectors_icons`.
   - Citations presse ou extraits YouTube → `search_web_factcheck_press` / `search_youtube_transcripts_clips`.
3. **Geler et importer** : stocker les fichiers réels localement avec SHA-256 et licence vérifiée, puis lancer `editing-studio script-visuals check` avant `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Zéro image fixe prolongée** : varier les plans et sources d'un beat à l'autre.
- **Critère de validation** : `script-visuals check` passe sans média manquant ni licence ambiguë.
