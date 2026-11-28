---
name: search-svg-vectors-icons
description: Rechercher des icônes, logos vectoriels et pictogrammes SVG gratuits via Iconify API (Material, Tabler, Lucide, Simple Icons, OpenMoji) et les nettoyer avec SVGO pour GraphicClip ou CodeMotion (gsap_local).
---

# Recherche Icônes & Vecteurs SVG (Iconify, Simple Icons, OpenMoji)

Utiliser ce skill pour obtenir des **SVG propres, légers, sans script ni URL distante**, prêts pour les **Niveaux 2 et 3** de l'échelle créative (`VectorRig`, `GraphicClip`, `gsap_local`).

## Sources couvertes sans clé API

- **Iconify API (`api.iconify.design`)** : fédère 200 000+ icônes open-source issues de 150+ collections :
  - UI & schémas épurés : `tabler:*`, `lucide:*`, `material-symbols:*`, `ph:*` (Phosphor)
  - Logos tech & marques : `simple-icons:*` (3 000+ marques en tracé mono-couleur propre)
  - Émojis & pictogrammes couleur : `openmoji:*` (CC BY-SA 4.0)

## Commandes prêtes à l'emploi

### 1. Rechercher des icônes par mot-clé (anglais de préférence)
```powershell
node tools/media-archive-search.mjs --provider iconify --query "microscope" --limit 12
node tools/media-archive-search.mjs --provider iconify --query "youtube" --limit 8
```
Le JSON retourne pour chaque icône : `id` (`prefix:name`), `collectionTitle`, `licenseName`, `licenseUrl` et `downloadUrl`.

### 2. Télécharger, sécuriser et optimiser via SVGO en une commande
```powershell
node tools/media-archive-search.mjs --provider iconify --query "camera" --limit 5 --pick "material-symbols:camera" --output-svg "medias/<folderId>/01_sources/images/icon-camera.svg"
```
*Ce que fait cette commande automatiquement :*
- Télécharge le SVG brut depuis `api.iconify.design`.
- Exécute `prepareSvgSource()` de `tools/svg-asset-prepare.mjs` (refuse `<script>`, `on*=`, URLs distantes, tout en autorisant les namespaces W3C standards `xmlns="http://www.w3.org/2000/svg"`).
- Retourne `viewBox`, `sha256` et la liste `animatable_layers`.

### 3. Nettoyage d'un SVG externe (ex. Wikimedia `filetype:drawing` ou unDraw)
```powershell
node tools/svg-asset-prepare.mjs --input "medias/<folderId>/01_sources/images/schema.svg" --in-place
```

## Bonnes pratiques motion design & droits
- **Couleur** : les icônes `tabler`, `lucide`, `material-symbols` et `simple-icons` utilisent `fill="currentColor"` ou `stroke="currentColor"` → tu peux injecter leur couleur directement dans ton composant `CodeMotion` / HTML / `GraphicClip`.
- **Licences** : vérifier `licenseName` retourné par Iconify (`MIT`, `Apache 2.0`, `ISC`, `CC0` n'exigent pas de crédit visible à l'écran ; `CC BY 4.0` comme *Solar* ou `CC BY-SA 4.0` comme *OpenMoji* demandent une mention dans les crédits).
- **Vectorisation d'une image raster** : si aucune icône SVG ne convient et que tu pars d'une image Google Flow ou photo, utiliser `vectorize.desktop` (`tools/vectorize_pipeline.py` avec VTracer).
