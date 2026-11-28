---
name: search-web-factcheck-press
description: Effectuer des recherches web autonomes sans clé API (ddgs + Wikipedia API) et extraire le texte propre d'articles/sources (trafilatura) sans navigateur externe, avec repli CEF intégré si protégé par Cloudflare.
---

# Recherche Web Autonome & Extraction d'Articles (Fact-Checking / Presse)

Utiliser ce skill avant ou pendant la recherche visuelle pour **vérifier des faits, dates exactes, noms propres, lieux, contextes historiques ou lire un article de presse / document institutionnel** afin de formuler des requêtes B-roll et archives ultra-précises.

## Règle de compatibilité mesurée

Lors des tests du 28 novembre 2026 avec `ddgs 9.16.1` :
- Certains backends individuels (`duckduckgo`, `brave`, `yahoo`, `mojeek`) peuvent renvoyer 0 résultat selon l'IP/throtlling.
- **`backend="auto"`** (puis repli **`bing`** et **`wikipedia`**) + l'**API Wikipedia directe** ont réussi systématiquement sans clé API.
- `tools/web_research_py.py web-search` implémente déjà cette cascade automatique.

## Prérequis Python

Si `.venv-web-research\Scripts\python.exe` n'existe pas encore :
```powershell
powershell -ExecutionPolicy Bypass -File tools/setup-web-research.ps1
```

## Commandes prêtes à l'emploi

### 1. Recherche Web multi-moteurs sans clé API
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py web-search --query "Apollo 11 NASA mission timeline" --limit 5
```

### 2. Recherche Wikipedia directe (ultra-rapide et fiable, zéro dépendance Python)
```powershell
node tools/media-archive-search.mjs --provider wikipedia --query "Affaire Chevaline" --lang fr --limit 5
```

### 3. Extraire le texte principal propre d'une page HTML (`trafilatura`)
Retire navigation, publicités et barres latérales et extrait `title`, `author`, `date`, `sitename` et `text` :
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py web-extract --url "https://en.wikipedia.org/wiki/Apollo_11" --max-chars 12000
```

## Arbre de repli (anti-blocage)

- **HTTP 403 / Challenge Cloudflare** (constaté par exemple sur `loc.gov`, `videvo.net`, certains sites de presse) :
  - Ne jamais lancer Chrome/Edge/Playwright externe.
  - Basculer vers le **navigateur CEF intégré (`chrome_sites`)** via `agent-control.mjs browser` / `browser_navigate_in_session` puis lire le DOM par CDP (`broll-resume` ou script `Runtime.evaluate`).
  - Si un CAPTCHA humain apparaît, prévenir l'utilisateur pour qu'il le valide dans l'onglet CEF sans jamais tenter de le contourner.
- **Fact-checking éditorial** : toujours croiser au moins deux sources primaires/institutionnelles (ex. Wikipedia + article de presse ou archive NASA/Wikimedia) avant d'injecter une date, un chiffre ou une carte géographique dans un `TextClip` ou une fiche `Visuels`.
