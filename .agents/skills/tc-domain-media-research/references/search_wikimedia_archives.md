<!-- source: track-content-desktop · section: visual_research · skill_id: search_wikimedia_archives -->

# Wikimedia & Wikidata

Interroge Wikimedia Commons et Wikipedia sans clé API pour récupérer photos réelles, portraits historiques, cartes, schémas et vidéos libres filtrés par licence.

## Intention

Ancrer les faits historiques, géographiques ou biographiques avec des documents photographiques et cartes authentiques.

## Quand utiliser

Lieu précis, personnalité, monument, photo d'époque, schéma encyclopédique ou document historique.

## Quand ne pas utiliser

Ne pas utiliser pour des B-rolls vidéo d'ambiance moderne (utiliser search_stock_video_public).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research search_wikimedia_archives
```

## Consigne agent

Applique le skill 'Wikimedia & Wikidata' : lis .agents/skills/tc-domain-media-research/references/search_wikimedia_archives.md. Utilise node tools/media-archive-search.mjs --provider wikimedia --query "<termes en anglais>" --kind image|video --pick <id> --manifest <manifest.json> pour filtrer strictement les licences CC0/PD/CC-BY/CC-BY-SA, puis télécharge dans medias/<folderId>/01_sources/ via video:media-research --acquire en conservant créateur et crédit.

## Procédure détaillée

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

## Procédure opérationnelle complète

Utiliser ce skill pour obtenir des **visuels réels vérifiables** (lieux précis, monuments, portraits historiques, cartes, schémas scientifiques, photos documentaires) avec métadonnées de licence structurées, **sans aucune clé API**.

### Quand l'utiliser / Quand ne pas l'utiliser

- **Utiliser** pour : documentaires, faits historiques, lieux géographiques nommés, objets techniques, cartes, portraits d'archives, photos encyclopédiques.
- **Ne pas utiliser** pour : plans cinématiques d'ambiance moderne (préférer `search_stock_video_public`) ou logos vectoriels UI simples (préférer `search_svg_vectors_icons`).

### Précontrôle

Vérifier Node 22+ et l'accès réseau vers `commons.wikimedia.org` :
```powershell
node tools/media-archive-search.mjs --provider wikimedia --query "microscope" --kind image --limit 3
```

### Méthode vérifiée

#### 1. Requête structurée via CLI du dépôt
`tools/media-archive-search.mjs` interroge `https://commons.wikimedia.org/w/api.php` avec :
- `generator=search`, `gsrnamespace=6` (espace `File:`)
- `prop=imageinfo&iiprop=url|size|mime|extmetadata`
- En-tête `User-Agent` conforme (exigé par Wikimedia).

Commandes par type :
```powershell
# Photos / gravures / scans (filetype:bitmap)
node tools/media-archive-search.mjs --provider wikimedia --query "Eiffel Tower 1900" --kind image --limit 8

# Vidéos libres (OGV / WebM, filetype:video)
node tools/media-archive-search.mjs --provider wikimedia --query "Apollo 11 moon" --kind video --limit 5

# Dessins / schémas / cartes vectorielles (filetype:drawing)
node tools/media-archive-search.mjs --provider wikimedia --query "solar system diagram" --kind svg --limit 5
```

#### 2. Filtrage strict des licences
- Le script conserve **uniquement** les fichiers dont `extmetadata.LicenseShortName` correspond à `Public domain`, `CC0`, `PD-*`, `CC BY` ou `CC BY-SA`, et **exclut** automatiquement toute mention `NC`, `ND`, `fair use` ou `copyrighted`.
- **Règle d'attribution :** pour `CC BY` / `CC BY-SA`, toujours conserver `creator` et `licenseName` dans les champs `credit` et `license` du candidat Visuels.

#### 3. Préparation du manifeste & acquisition dans le hub média
```powershell
node tools/media-archive-search.mjs --provider wikimedia --query "Barbara McClintock laboratory" --kind image --limit 5 --pick wikimedia-<pageid> --manifest project/<folderId>/production/wm-research.json
pnpm run video:media-research --manifest project/<folderId>/production/wm-research.json --local-project-id <folderId> --acquire
```
*Note :* Le téléchargeur `tools/media-research-core.mjs` autorise explicitement `upload.wikimedia.org` et `commons.wikimedia.org` avec le bon `User-Agent` et vérifie le MIME et le SHA-256.

#### 4. Repli / Astuces de requête
- Si 0 résultat en français : traduire les mots-clés en **anglais** (le catalogue Wikimedia Commons est majoritairement indexé en anglais).
- Pour trouver d'abord le nom exact d'un lieu, monument ou personnage avant de chercher des images :
  ```powershell
  node tools/media-archive-search.mjs --provider wikipedia --query "Affaire Chevaline" --lang fr --limit 5
  ```
- Si un fichier vidéo Wikimedia est en `.ogv` ou `.webm` non lu nativement par un pipeline cible H.264, le convertir en MP4 H.264 dans le hub avec FFmpeg (`libopenh264` si `libx264` absent) et recalculer son SHA-256.
- Pour un fichier SVG Wikimedia, toujours le passer par `node tools/svg-asset-prepare.mjs --input <fichier.svg> --in-place` afin de vérifier l'absence de script ou lien externe.
