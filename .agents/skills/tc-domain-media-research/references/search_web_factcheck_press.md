<!-- source: track-content-desktop · section: visual_research · skill_id: search_web_factcheck_press -->

# Recherche Web & Presse

Effectue des recherches web sans clé API (ddgs auto/bing + Wikipedia API) et extrait le texte propre d'articles via trafilatura pour vérifier faits, dates et lieux.

## Intention

Vérifier les faits exacts et le contexte documentaire avant de formuler des requêtes visuelles précises ou d'afficher une donnée à l'écran.

## Quand utiliser

Vérification de date, lieu, nom propre, article de presse ou source institutionnelle avant recherche média.

## Quand ne pas utiliser

Ne pas utiliser pour télécharger des B-rolls vidéo (utiliser search_stock_video_public).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research search_web_factcheck_press
```

## Consigne agent

Applique le skill 'Recherche Web & Presse' : lis .agents/skills/tc-domain-media-research/references/search_web_factcheck_press.md. Utilise .venv-web-research\Scripts\python.exe tools/web_research_py.py web-search / web-extract et node tools/media-archive-search.mjs --provider wikipedia. En cas de 403/Cloudflare, bascule vers le navigateur CEF intégré (chrome_sites), jamais vers un navigateur externe.

## Procédure détaillée

# Recherche Web, Fact-Check & Presse (`search_web_factcheck_press`)

## Objectif & périmètre

Ce skill permet d'effectuer des recherches web autonomes et d'extraire le texte propre d'articles de presse, rapports officiels ou pages Wikipédia pour vérifier les faits d'un script et produire des citations sourcées (titre, média, date) affichables à l'écran.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
```

## Procédure étape par étape

1. **Vérifier chaque affirmation chiffrée ou date** : croiser au moins deux sources primaires ou reconnues (articles de presse, études, documentation officielle, Wikipedia/Wikidata).
2. **Extraire la citation exacte** : relever le nom du média/auteur, la date de publication et l'extrait textuel fidèle sans déformer le sens.
3. **Préparer l'habillage visuel de preuve** : si la citation doit apparaître à l'écran, utiliser un template `framed_card` ou `split_screen_title` avec la source clairement lisible.
4. **Enregistrer les sources** dans le dossier du projet pour traçabilité lors de l'audit final.

## Pièges à éviter & critères de vérification

- **Ne jamais inventer une date, un chiffre ou un nom de média** : toute donnée non vérifiée doit être reformulée ou retirée.
- **Ne pas utiliser de navigateur externe** : passer par les outils autonomes ou le CEF intégré si un site est protégé.
- **Critère de validation** : chaque chiffre/citation clé est sourcé, daté et fidèle au texte original.

## Procédure opérationnelle complète

Utiliser ce skill avant ou pendant la recherche visuelle pour **vérifier des faits, dates exactes, noms propres, lieux, contextes historiques ou lire un article de presse / document institutionnel** afin de formuler des requêtes B-roll et archives ultra-précises.

### Règle de compatibilité mesurée

Lors des tests du 28 novembre 2026 avec `ddgs 9.16.1` :
- Certains backends individuels (`duckduckgo`, `brave`, `yahoo`, `mojeek`) peuvent renvoyer 0 résultat selon l'IP/throtlling.
- **`backend="auto"`** (puis repli **`bing`** et **`wikipedia`**) + l'**API Wikipedia directe** ont réussi systématiquement sans clé API.
- `tools/web_research_py.py web-search` implémente déjà cette cascade automatique.

### Prérequis Python

Si `.venv-web-research\Scripts\python.exe` n'existe pas encore :
```powershell
powershell -ExecutionPolicy Bypass -File tools/setup-web-research.ps1
```

### Commandes prêtes à l'emploi

#### 1. Recherche Web multi-moteurs sans clé API
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py web-search --query "Apollo 11 NASA mission timeline" --limit 5
```

#### 2. Recherche Wikipedia directe (ultra-rapide et fiable, zéro dépendance Python)
```powershell
node tools/media-archive-search.mjs --provider wikipedia --query "Affaire Chevaline" --lang fr --limit 5
```

#### 3. Extraire le texte principal propre d'une page HTML (`trafilatura`)
Retire navigation, publicités et barres latérales et extrait `title`, `author`, `date`, `sitename` et `text` :
```powershell
.venv-web-research\Scripts\python.exe tools/web_research_py.py web-extract --url "https://en.wikipedia.org/wiki/Apollo_11" --max-chars 12000
```

### Arbre de repli (anti-blocage)

- **HTTP 403 / Challenge Cloudflare** (constaté par exemple sur `loc.gov`, `videvo.net`, certains sites de presse) :
  - Ne jamais lancer Chrome/Edge/Playwright externe.
  - Basculer vers le **navigateur CEF intégré (`chrome_sites`)** via `agent-control.mjs browser` / `browser_navigate_in_session` puis lire le DOM par CDP (`broll-resume` ou script `Runtime.evaluate`).
  - Si un CAPTCHA humain apparaît, prévenir l'utilisateur pour qu'il le valide dans l'onglet CEF sans jamais tenter de le contourner.
- **Fact-checking éditorial** : toujours croiser au moins deux sources primaires/institutionnelles (ex. Wikipedia + article de presse ou archive NASA/Wikimedia) avant d'injecter une date, un chiffre ou une carte géographique dans un `TextClip` ou une fiche `Visuels`.
