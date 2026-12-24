<!-- source: track-content-desktop · section: visual_research · skill_id: search_internet_archive -->

# Internet Archive & Prelinger

Recherche des films domaine public et archives Prelinger sur Archive.org, puis extrait uniquement des coupes courtes (3-6 s) via FFmpeg HTTP range et PySceneDetect.

## Intention

Apporter de véritables séquences d'archives cinéma/TV domaine public sans télécharger des fichiers entiers de plusieurs centaines de Mo.

## Quand utiliser

Évocation d'époque (1920–1980), industrie ancienne, journaux télévisés rétro, science d'archive.

## Quand ne pas utiliser

Ne pas utiliser pour des B-rolls modernes 4K (utiliser search_stock_video_public).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research search_internet_archive
```

## Consigne agent

Applique le skill 'Internet Archive & Prelinger' : lis .agents/skills/tc-domain-media-research/references/search_internet_archive.md. Cherche via node tools/media-archive-search.mjs --provider internet-archive --collection prelinger --query "<termes>", vérifie licenseurl/rights Public Domain, puis extrais uniquement un segment court (3 à 6 s) par FFmpeg HTTP range (-ss <t> -t 4 -c:v libopenh264 -an) vers medias/<folderId>/01_sources/b-roll/.

## Procédure détaillée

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

## Procédure opérationnelle complète

Utiliser ce skill pour illustrer des passages **historiques, rétro, industriels, scientifiques ou documentaires** avec de vraies images d'archives en **domaine public**, sans télécharger des longs-métrages entiers de 500 Mo.

### Quand l'utiliser / Quand ne pas l'utiliser

- **Utiliser** pour : années 1920–1980, archives TV/cinéma libres, **Prelinger Archives**, vie quotidienne ancienne, usines, aviation/espace rétro.
- **Ne pas utiliser** pour : plans 4K modernes ou clips esthétiques contemporains (utiliser `search_stock_video_public`).

### Méthode vérifiée

#### 1. Recherche & inspection des métadonnées sans clé
```powershell
# Recherche dans Prelinger Archives (ou sans --collection pour tout archive.org)
node tools/media-archive-search.mjs --provider internet-archive --collection prelinger --query "science laboratory" --limit 6
```
Ce que fait le script :
1. Interroge `https://archive.org/advancedsearch.php?output=json` trié par téléchargements décroissants.
2. Lit `https://archive.org/metadata/<identifier>` pour chaque item.
3. Filtre strictement les items dont `licenseurl` ou `rights` indique `publicdomain` ou `creativecommons.org/licenses/by*` (pas de NC/ND).
4. Repère les MP4 disponibles (en écartant les versions dégradées `_512kb.mp4` sauf nécessité) et construit l'URL HTTPS directe `https://archive.org/download/<id>/<fichier>.mp4`.

#### 2. Règle d'or : ne jamais télécharger un film entier de 60–300 Mo pour 4 secondes !
L'expérimentation vérifiée confirme que `archive.org/download/.../*.mp4` supporte le **seek HTTP range directement dans FFmpeg** (`< 1 Mo` transféré pour 4 s) :
```powershell
ffmpeg -y -ss 15 -t 4 -i "https://archive.org/download/<identifier>/<fichier>.mp4" -c:v libopenh264 -an "medias/<folderId>/01_sources/b-roll/SC01_BROLL_ia-<slug>_cut.mp4"
```
*Vérifier ensuite avec `ffprobe` la durée, le codec et la résolution (souvent `640×480` ou `720×480` sur Prelinger — adapter le cadrage ou l'habillage en conséquence dans la composition 16:9).*

#### 3. Détecter automatiquement les coupes propres (PySceneDetect)
Si tu as besoin de choisir le meilleur plan à l'intérieur d'un extrait de 30–60 s :
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py scene-detect --video "<chemin.mp4>" --threshold 27.0
```
*Puis extraire des images clés avec FFmpeg et inspecter visuellement avant de valider le plan.*

#### 4. Repli / Vigilance droits
- **Attention :** Tout ce qui est sur Internet Archive n'est **pas** dans le domaine public ! Beaucoup d'uploads récents sont protégés par droit d'auteur. Toujours contrôler `licenseurl` / `rights` dans le JSON retourné par `metadata/<id>`, et privilégier les collections `prelinger`, `classic_tv`, `us_government` ou `feature_films` explicitement marquées `Public Domain`.
- Si le flux HTTP direct dans FFmpeg renvoie une redirection ou timeout, télécharger via un manifeste `provider: "internet-archive"` avec `media-research-core.mjs` (qui accepte `archive.org` et `*.archive.org`) si le MP4 fait `< 100 Mio`.
