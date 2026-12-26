<!-- source: track-content-desktop · section: visual_research · skill_id: search_youtube_transcripts_clips -->

# YouTube & Clips Référence

Recherche sur YouTube et extrait métadonnées et transcriptions minutées (yt-dlp + youtube-transcript-api) sans navigateur externe, avec gestion stricte des droits.

## Intention

Repérer des passages parlés exacts, citations et sources Creative Commons vérifiées (ou extraits Clip.Cafe strictement reference_only).

## Quand utiliser

Besoin d'une réplique précise, d'une transcription minutée FR/EN ou d'un repérage sur vidéo longue.

## Quand ne pas utiliser

Ne pas utiliser pour des médias libres garantis sans attribution complexe (utiliser search_stock_video_public ou search_open_museums_science).

## Commande CLI

```text
track-content-desktop --compact editing-studio copyright audit
track-content-desktop --compact editing-studio skills show visual_research search_youtube_transcripts_clips
```

## Consigne agent

Applique le skill 'YouTube & Clips Référence' : lis .agents/skills/tc-domain-media-research/references/search_youtube_transcripts_clips.md et memory/agents/10-recherche-medias-broll.md § YouTube. Utilise .venv-web-research\Scripts\python.exe tools/web_research_py.py yt-search / yt-info / yt-transcript (ou CEF intégré en repli). Ne présume jamais qu'une vidéo YouTube est libre de droits ; Clip.Cafe reste strictement reference_only.

## Procédure détaillée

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

## Procédure opérationnelle complète

Utiliser ce skill pour **repérer une citation parlée, retrouver un moment précis dans une vidéo, vérifier une source officielle (ex. Blender CC BY, NASA) ou consulter Clip.Cafe comme référence**.

### Avertissement juridique obligatoire

- **Présence sur YouTube ≠ libre de droits.**
- Le champ `license` de `yt-dlp` peut valoir `null` même sur une vidéo Creative Commons (constaté en test sur *Sintel*). Vérifier la description, la chaîne officielle et le site de l'auteur (ex. `durian.blender.org` pour *Sintel* sous **CC BY 3.0**).
- **Clip.Cafe** est strictement **`reference_only`** ([10-recherche-medias-broll.md](../../../../memory/agents/10-recherche-medias-broll.md#clipcafe--repérage-concret-et-statut-de-référence)) : jamais publié dans un montage commercial sans obtention séparée des droits.

### Prérequis Python

Si `.venv-web-research\Scripts\python.exe` n'existe pas encore :
```powershell
powershell -ExecutionPolicy Bypass -File tools/setup-web-research.ps1
```

### Commandes prêtes à l'emploi

#### 1. Rechercher des vidéos YouTube sans clé API
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py yt-search --query "blender sintel open movie" --limit 5
```

#### 2. Lire les métadonnées, langues de sous-titres et description (sans télécharger la vidéo)
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py yt-info --url "https://www.youtube.com/watch?v=eRsGyueVLvQ"
```

#### 3. Extraire la transcription minutée complète (FR / EN)
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py yt-transcript --url "https://www.youtube.com/watch?v=eRsGyueVLvQ" --langs fr,en
```
*Sortie JSON :* chaque segment contient `start_seconds`, `duration_seconds` et `text`, plus `is_generated` (`false` = sous-titres éditoriaux, `true` = sous-titres automatiques).

### Règle des 3 bases temporelles et coupes propres

Toujours distinguer séparément :
1. **Base narration du montage** (où le clip ira dans `Composition`)
2. **Base vidéo source complète** (ex. `134.750 s → 137.850 s`)
3. **Base fichier local découpé** (après extraction avec marges : ex. `-250 ms` avant et `+350 ms` après, si le début du clip correspond à `134.750 s`, une réplique à `135.000 s` démarre à `250 ms` dans le fichier local).

Ne jamais deviner les fins de phrase depuis un sous-titre seul : inspecter visuellement les frames avant/après (changement de plan, geste) et vérifier la quantification à la cadence exacte (`fps`) avec `ffprobe`.

### Repli si `youtube-transcript-api` échoue (IP bloquée ou sous-titres désactivés)

1. Ouvrir la page `/watch` dans le **navigateur CEF intégré (`chrome_sites`)** et lire le panneau **Afficher la transcription** par CDP.
2. Ou, pour une source locale autorisée déjà importée dans le projet, utiliser le module natif **`speech.sources` → `speech.preflight` → `speech.analyze`**.
