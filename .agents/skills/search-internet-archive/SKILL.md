---
name: search-internet-archive
description: Rechercher des films domaine public, archives Prelinger et séquences historiques sur Internet Archive, puis extraire uniquement des coupes courtes (3-6 s) par HTTP range + FFmpeg et détecter les changements de plans.
---

# Recherche Internet Archive (Prelinger & Domaine Public)

Utiliser ce skill pour illustrer des passages **historiques, rétro, industriels, scientifiques ou documentaires** avec de vraies images d'archives en **domaine public**, sans télécharger des longs-métrages entiers de 500 Mo.

## Quand l'utiliser / Quand ne pas l'utiliser

- **Utiliser** pour : années 1920–1980, archives TV/cinéma libres, **Prelinger Archives**, vie quotidienne ancienne, usines, aviation/espace rétro.
- **Ne pas utiliser** pour : plans 4K modernes ou clips esthétiques contemporains (utiliser `search-stock-video-public`).

## Méthode vérifiée

### 1. Recherche & inspection des métadonnées sans clé
```powershell
# Recherche dans Prelinger Archives (ou sans --collection pour tout archive.org)
node tools/media-archive-search.mjs --provider internet-archive --collection prelinger --query "science laboratory" --limit 6
```
Ce que fait le script :
1. Interroge `https://archive.org/advancedsearch.php?output=json` trié par téléchargements décroissants.
2. Lit `https://archive.org/metadata/<identifier>` pour chaque item.
3. Filtre strictement les items dont `licenseurl` ou `rights` indique `publicdomain` ou `creativecommons.org/licenses/by*` (pas de NC/ND).
4. Repère les MP4 disponibles (en écartant les versions dégradées `_512kb.mp4` sauf nécessité) et construit l'URL HTTPS directe `https://archive.org/download/<id>/<fichier>.mp4`.

### 2. Règle d'or : ne jamais télécharger un film entier de 60–300 Mo pour 4 secondes !
L'expérimentation vérifiée confirme que `archive.org/download/.../*.mp4` supporte le **seek HTTP range directement dans FFmpeg** (`< 1 Mo` transféré pour 4 s) :
```powershell
ffmpeg -y -ss 15 -t 4 -i "https://archive.org/download/<identifier>/<fichier>.mp4" -c:v libopenh264 -an "medias/<folderId>/01_sources/b-roll/SC01_BROLL_ia-<slug>_cut.mp4"
```
*Vérifier ensuite avec `ffprobe` la durée, le codec et la résolution (souvent `640×480` ou `720×480` sur Prelinger — adapter le cadrage ou l'habillage en conséquence dans la composition 16:9).*

### 3. Détecter automatiquement les coupes propres (PySceneDetect)
Si tu as besoin de choisir le meilleur plan à l'intérieur d'un extrait de 30–60 s :
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py scene-detect --video "<chemin.mp4>" --threshold 27.0
```
*Puis extraire des images clés avec FFmpeg et inspecter visuellement avant de valider le plan.*

### 4. Repli / Vigilance droits
- **Attention :** Tout ce qui est sur Internet Archive n'est **pas** dans le domaine public ! Beaucoup d'uploads récents sont protégés par droit d'auteur. Toujours contrôler `licenseurl` / `rights` dans le JSON retourné par `metadata/<id>`, et privilégier les collections `prelinger`, `classic_tv`, `us_government` ou `feature_films` explicitement marquées `Public Domain`.
- Si le flux HTTP direct dans FFmpeg renvoie une redirection ou timeout, télécharger via un manifeste `provider: "internet-archive"` avec `media-research-core.mjs` (qui accepte `archive.org` et `*.archive.org`) si le MP4 fait `< 100 Mio`.
