---
name: search-youtube-transcripts-clips
description: Rechercher des vidéos YouTube, lire métadonnées et transcriptions minutées sans navigateur (yt-dlp + youtube-transcript-api), gérer les 3 bases temporelles et respecter les limites de droits (CC BY vs reference_only).
---

# Recherche YouTube, Transcriptions & Repérage de Clips

Utiliser ce skill pour **repérer une citation parlée, retrouver un moment précis dans une vidéo, vérifier une source officielle (ex. Blender CC BY, NASA) ou consulter Clip.Cafe comme référence**.

## Avertissement juridique obligatoire

- **Présence sur YouTube ≠ libre de droits.**
- Le champ `license` de `yt-dlp` peut valoir `null` même sur une vidéo Creative Commons (constaté en test sur *Sintel*). Vérifier la description, la chaîne officielle et le site de l'auteur (ex. `durian.blender.org` pour *Sintel* sous **CC BY 3.0**).
- **Clip.Cafe** est strictement **`reference_only`** ([10-recherche-medias-broll.md](../../../memory/agents/10-recherche-medias-broll.md#L225-L231)) : jamais publié dans un montage commercial sans obtention séparée des droits.

## Prérequis Python

Si `.venv-web-research\Scripts\python.exe` n'existe pas encore :
```powershell
powershell -ExecutionPolicy Bypass -File tools/setup-web-research.ps1
```

## Commandes prêtes à l'emploi

### 1. Rechercher des vidéos YouTube sans clé API
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py yt-search --query "blender sintel open movie" --limit 5
```

### 2. Lire les métadonnées, langues de sous-titres et description (sans télécharger la vidéo)
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py yt-info --url "https://www.youtube.com/watch?v=eRsGyueVLvQ"
```

### 3. Extraire la transcription minutée complète (FR / EN)
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py yt-transcript --url "https://www.youtube.com/watch?v=eRsGyueVLvQ" --langs fr,en
```
*Sortie JSON :* chaque segment contient `start_seconds`, `duration_seconds` et `text`, plus `is_generated` (`false` = sous-titres éditoriaux, `true` = sous-titres automatiques).

## Règle des 3 bases temporelles et coupes propres

Toujours distinguer séparément :
1. **Base narration du montage** (où le clip ira dans `Composition`)
2. **Base vidéo source complète** (ex. `134.750 s → 137.850 s`)
3. **Base fichier local découpé** (après extraction avec marges : ex. `-250 ms` avant et `+350 ms` après, si le début du clip correspond à `134.750 s`, une réplique à `135.000 s` démarre à `250 ms` dans le fichier local).

Ne jamais deviner les fins de phrase depuis un sous-titre seul : inspecter visuellement les frames avant/après (changement de plan, geste) et vérifier la quantification à la cadence exacte (`fps`) avec `ffprobe`.

## Repli si `youtube-transcript-api` échoue (IP bloquée ou sous-titres désactivés)

1. Ouvrir la page `/watch` dans le **navigateur CEF intégré (`chrome_sites`)** et lire le panneau **Afficher la transcription** par CDP.
2. Ou, pour une source locale autorisée déjà importée dans le projet, utiliser le module natif **`speech.sources` → `speech.preflight` → `speech.analyze`**.
