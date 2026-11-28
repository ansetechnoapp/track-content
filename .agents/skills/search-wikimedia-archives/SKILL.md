---
name: search-wikimedia-archives
description: Rechercher, filtrer par licence libre et acquérir des photos, cartes, schémas et vidéos depuis Wikimedia Commons et Wikipedia/Wikidata sans clé API ni navigateur externe.
---

# Recherche Wikimedia Commons & Wikipedia/Wikidata

Utiliser ce skill pour obtenir des **visuels réels vérifiables** (lieux précis, monuments, portraits historiques, cartes, schémas scientifiques, photos documentaires) avec métadonnées de licence structurées, **sans aucune clé API**.

## Quand l'utiliser / Quand ne pas l'utiliser

- **Utiliser** pour : documentaires, faits historiques, lieux géographiques nommés, objets techniques, cartes, portraits d'archives, photos encyclopédiques.
- **Ne pas utiliser** pour : plans cinématiques d'ambiance moderne (préférer `search-stock-video-public`) ou logos vectoriels UI simples (préférer `search-svg-vectors-icons`).

## Précontrôle

Vérifier Node 22+ et l'accès réseau vers `commons.wikimedia.org` :
```powershell
node tools/media-archive-search.mjs --provider wikimedia --query "microscope" --kind image --limit 3
```

## Méthode vérifiée

### 1. Requête structurée via CLI du dépôt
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

### 2. Filtrage strict des licences
- Le script conserve **uniquement** les fichiers dont `extmetadata.LicenseShortName` correspond à `Public domain`, `CC0`, `PD-*`, `CC BY` ou `CC BY-SA`, et **exclut** automatiquement toute mention `NC`, `ND`, `fair use` ou `copyrighted`.
- **Règle d'attribution :** pour `CC BY` / `CC BY-SA`, toujours conserver `creator` et `licenseName` dans les champs `credit` et `license` du candidat Visuels.

### 3. Préparation du manifeste & acquisition dans le hub média
```powershell
node tools/media-archive-search.mjs --provider wikimedia --query "Barbara McClintock laboratory" --kind image --limit 5 --pick wikimedia-<pageid> --manifest project/<folderId>/production/wm-research.json
pnpm run video:media-research --manifest project/<folderId>/production/wm-research.json --local-project-id <folderId> --acquire
```
*Note :* Le téléchargeur `tools/media-research-core.mjs` autorise explicitement `upload.wikimedia.org` et `commons.wikimedia.org` avec le bon `User-Agent` et vérifie le MIME et le SHA-256.

### 4. Repli / Astuces de requête
- Si 0 résultat en français : traduire les mots-clés en **anglais** (le catalogue Wikimedia Commons est majoritairement indexé en anglais).
- Pour trouver d'abord le nom exact d'un lieu, monument ou personnage avant de chercher des images :
  ```powershell
  node tools/media-archive-search.mjs --provider wikipedia --query "Affaire Chevaline" --lang fr --limit 5
  ```
- Si un fichier vidéo Wikimedia est en `.ogv` ou `.webm` non lu nativement par un pipeline cible H.264, le convertir en MP4 H.264 dans le hub avec FFmpeg (`libopenh264` si `libx264` absent) et recalculer son SHA-256.
- Pour un fichier SVG Wikimedia, toujours le passer par `node tools/svg-asset-prepare.mjs --input <fichier.svg> --in-place` afin de vérifier l'absence de script ou lien externe.
