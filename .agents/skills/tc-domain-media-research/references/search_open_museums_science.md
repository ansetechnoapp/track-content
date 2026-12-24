<!-- source: track-content-desktop · section: visual_research · skill_id: search_open_museums_science -->

# Musées & NASA (CC0)

Interroge sans clé API les collections CC0 et domaine public de la NASA, The Met Museum (v1.1), Art Institute of Chicago (IIIF) et Openverse.

## Intention

Fournir des gravures, tableaux anciens, images spatiales, lancements et photos CC0 sans filigrane ni inscription.

## Quand utiliser

Espace, astrophysique, histoire de l'art, gravures anciennes, architecture classique ou recherche CC0 multi-collections.

## Quand ne pas utiliser

Ne pas utiliser pour des icônes vectorielles UI (utiliser search_svg_vectors_icons).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research search_open_museums_science
```

## Consigne agent

Applique le skill 'Musées & NASA (CC0)' : lis .agents/skills/tc-domain-media-research/references/search_open_museums_science.md. Interroge node tools/media-archive-search.mjs --provider nasa|met-museum|art-institute-chicago (ou pnpm run video:openverse-search) pour sélectionner un actif CC0/domaine public vérifié, puis télécharge le fichier réel dans medias/<folderId>/01_sources/ via video:media-research --acquire.

## Procédure détaillée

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

## Procédure opérationnelle complète

Utiliser ce skill pour obtenir des **visuels scientifiques, spatiaux, artistiques, gravures anciennes et photographies CC0** via des APIs officielles gratuites sans clé.

### Sources couvertes et état vérifié

| Fournisseur | Spécialité | Endpoint vérifié | Licence |
|---|---|---|---|
| **NASA Image & Video Library** | Espace, Terre, lancements, télescopes, laboratoires (vidéos MP4 + photos) | `https://images-api.nasa.gov/search` + `asset.json` (réécriture `http://` → `https://`) | Domaine public US (mention NASA recommandée) |
| **The Met Museum** | 500 000+ œuvres, gravures, manuscrits, objets historiques HD | **`/public/collection/v1.1/search`** *(v1 retirée le 2026-10-01)* + `/public/collection/v1/objects/{id}` | **CC0 1.0** (`isPublicDomain=true`) |
| **Art Institute of Chicago** | Peintures, croquis, photographies d'art via IIIF | `https://api.artic.edu/api/v1/artworks/search` + IIIF `/full/843,/0/default.jpg` | **CC0 1.0** (`is_public_domain=true`) |
| **Openverse** | Méta-moteur d'images libres multi-sources | `https://api.openverse.org/v1/images/` via `tools/openverse-image-search.mjs` | Filtré `cc0,pdm` (vérifier page source!) |
| **Library of Congress** | Archives US (`loc.gov/?fo=json`) | Protégé Cloudflare (HTTP 403 en script direct) → **ouvrir uniquement dans CEF intégré (`chrome_sites`)** | Domaine public / *No known restrictions* |

### Commandes prêtes à l'emploi

#### 1. NASA (vidéos & photos)
```powershell
node tools/media-archive-search.mjs --provider nasa --query "apollo 11 launch" --kind video --limit 5 --pick nasa-<id> --manifest project/<folderId>/production/nasa.json
node tools/media-archive-search.mjs --provider nasa --query "earth from space" --kind image --limit 5 --pick nasa-<id> --manifest project/<folderId>/production/nasa-img.json
pnpm run video:media-research --manifest project/<folderId>/production/nasa.json --local-project-id <folderId> --acquire
```
*Note critique :* l'API NASA renvoie souvent des URL `http://images-assets.nasa.gov/...` dans son manifeste ; `media-archive-search.mjs` les bascule automatiquement en `https://` (vérifié HTTP 200).

#### 2. The Met Museum & Art Institute of Chicago (CC0)
```powershell
node tools/media-archive-search.mjs --provider met-museum --query "astronomy" --limit 6 --pick met-203938 --manifest project/<folderId>/production/met.json
node tools/media-archive-search.mjs --provider art-institute-chicago --query "landscape" --limit 6 --pick aic-23119 --manifest project/<folderId>/production/aic.json
pnpm run video:media-research --manifest project/<folderId>/production/met.json --local-project-id <folderId> --acquire
```
*Piège connu corrigé :* `/public/collection/v1/search` du Met renvoie HTTP 410 depuis le `2026-10-01` ; utiliser exclusivement **`v1.1/search`** pour la recherche et **`v1/objects/{id}`** pour les détails.

#### 3. Openverse (images fixes CC0 / PDM)
```powershell
pnpm run video:openverse-search --query "microscope laboratory" --license cc0,pdm --limit 8
pnpm run video:openverse-search --query "microscope laboratory" --license cc0,pdm --limit 8 --pick <uuid> --manifest project/<folderId>/production/openverse.json
pnpm run video:media-research --manifest project/<folderId>/production/openverse.json --local-project-id <folderId> --acquire
```
*Important (pnpm 10) :* ne pas insérer `--` avant `--query`, cela casse le parseur d'options. Toujours vérifier la page originale (`sourceUrl`) car l'index Openverse ne garantit pas l'exactitude de la licence.
