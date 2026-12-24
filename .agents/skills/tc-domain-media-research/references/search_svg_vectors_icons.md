<!-- source: track-content-desktop · section: visual_research · skill_id: search_svg_vectors_icons -->

# Icônes & Vecteurs SVG

Recherche 200 000+ icônes et logos vectoriels sur Iconify API (Material, Tabler, Lucide, Simple Icons, OpenMoji) et les nettoie automatiquement via SVGO.

## Intention

Alimenter les infographies, schémas et animations Niveau 2/3 (VectorRig / GraphicClip / gsap_local) avec des SVG propres et sûrs.

## Quand utiliser

Besoin de pictogrammes, logos technologiques, flèches, symboles d'interface ou schémas vectoriels animables.

## Quand ne pas utiliser

Ne pas utiliser pour des photographies ou vidéos réelles (utiliser search_stock_video_public ou search_wikimedia_archives).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research search_svg_vectors_icons
```

## Consigne agent

Applique le skill 'Icônes & Vecteurs SVG' : lis .agents/skills/tc-domain-media-research/references/search_svg_vectors_icons.md. Cherche via node tools/media-archive-search.mjs --provider iconify --query "<terme>" puis télécharge et nettoie via --pick <prefix:name> --output-svg medias/<folderId>/01_sources/images/<nom>.svg (SVGO vérifié sans script ni URL distante). Vérifie la licence (MIT/Apache/CC0 vs CC BY) et intègre dans la composition.

## Procédure détaillée

# Recherche Icônes & Vecteurs SVG (`search_svg_vectors_icons`)

## Objectif & périmètre

Ce skill permet de rechercher des icônes, logos vectoriels et pictogrammes SVG gratuits via l'API Iconify (Material, Tabler, Lucide, Simple Icons, OpenMoji) et de les préparer proprement pour les animations graphiques (`CodeMotion` / `GraphicClip` / `VectorRig`).

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio svg-path parse --file <chemin_svg>
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
```

## Procédure étape par étape

1. **Rechercher sur Iconify** : interroger les collections libres (`lucide`, `tabler`, `mdi`, `simple-icons`) pour trouver des pictogrammes cohérents dans un même style (trait uniforme ou plein).
2. **Télécharger le SVG brut** dans `medias/<folderId>/01_sources/` et vérifier qu'il ne contient ni script ni référence externe.
3. **Valider les tracés vectoriels** : si le SVG doit être animé par tracé (`stroke-dashoffset`) ou morphing, l'inspecter via `editing-studio svg-path parse`.
4. **Importer dans la composition** : intégrer le SVG dans un `GraphicClip` ou un `CodeMotion` et vérifier le contraste sur le fond de la scène.

## Pièges à éviter & critères de vérification

- **Ne pas mélanger des styles d'icônes incompatibles** (ex. icône filaire fine à côté d'un emoji 3D) dans la même séquence.
- **Critère de validation** : SVG propre, licence libre (MIT/Apache/CC0), tracés lisibles à l'écran.

## Procédure opérationnelle complète

Utiliser ce skill pour obtenir des **SVG propres, légers, sans script ni URL distante**, prêts pour les **Niveaux 2 et 3** de l'échelle créative (`VectorRig`, `GraphicClip`, `gsap_local`).

### Sources couvertes sans clé API

- **Iconify API (`api.iconify.design`)** : fédère 200 000+ icônes open-source issues de 150+ collections :
  - UI & schémas épurés : `tabler:*`, `lucide:*`, `material-symbols:*`, `ph:*` (Phosphor)
  - Logos tech & marques : `simple-icons:*` (3 000+ marques en tracé mono-couleur propre)
  - Émojis & pictogrammes couleur : `openmoji:*` (CC BY-SA 4.0)

### Commandes prêtes à l'emploi

#### 1. Rechercher des icônes par mot-clé (anglais de préférence)
```powershell
node tools/media-archive-search.mjs --provider iconify --query "microscope" --limit 12
node tools/media-archive-search.mjs --provider iconify --query "youtube" --limit 8
```
Le JSON retourne pour chaque icône : `id` (`prefix:name`), `collectionTitle`, `licenseName`, `licenseUrl` et `downloadUrl`.

#### 2. Télécharger, sécuriser et optimiser via SVGO en une commande
```powershell
node tools/media-archive-search.mjs --provider iconify --query "camera" --limit 5 --pick "material-symbols:camera" --output-svg "medias/<folderId>/01_sources/images/icon-camera.svg"
```
*Ce que fait cette commande automatiquement :*
- Télécharge le SVG brut depuis `api.iconify.design`.
- Exécute `prepareSvgSource()` de `tools/svg-asset-prepare.mjs` (refuse `<script>`, `on*=`, URLs distantes, tout en autorisant les namespaces W3C standards `xmlns="http://www.w3.org/2000/svg"`).
- Retourne `viewBox`, `sha256` et la liste `animatable_layers`.

#### 3. Nettoyage d'un SVG externe (ex. Wikimedia `filetype:drawing` ou unDraw)
```powershell
node tools/svg-asset-prepare.mjs --input "medias/<folderId>/01_sources/images/schema.svg" --in-place
```

### Bonnes pratiques motion design & droits
- **Couleur** : les icônes `tabler`, `lucide`, `material-symbols` et `simple-icons` utilisent `fill="currentColor"` ou `stroke="currentColor"` → tu peux injecter leur couleur directement dans ton composant `CodeMotion` / HTML / `GraphicClip`.
- **Licences** : vérifier `licenseName` retourné par Iconify (`MIT`, `Apache 2.0`, `ISC`, `CC0` n'exigent pas de crédit visible à l'écran ; `CC BY 4.0` comme *Solar* ou `CC BY-SA 4.0` comme *OpenMoji* demandent une mention dans les crédits).
- **Vectorisation d'une image raster** : si aucune icône SVG ne convient et que tu pars d'une image Google Flow ou photo, utiliser `vectorize.desktop` (`tools/vectorize_pipeline.py` avec VTracer).
