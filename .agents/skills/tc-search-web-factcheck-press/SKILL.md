---
name: tc-search-web-factcheck-press
description: "Effectue des recherches web sans clé API (ddgs auto/bing + Wikipedia API) et extrait le texte propre d'articles via trafilatura pour vérifier faits, dates et lieux. Utiliser quand : Vérification de date, lieu, nom propre, article de presse ou source institutionnelle avant recherche média."
metadata:
source: track-content-desktop
section: visual_research
skill_id: search_web_factcheck_press
entry_command: "editing-studio script-visuals check"
---

# Recherche Web & Presse

## Intention

Vérifier les faits exacts et le contexte documentaire avant de formuler des requêtes visuelles précises ou d'afficher une donnée à l'écran.

## Quand l'utiliser

Vérification de date, lieu, nom propre, article de presse ou source institutionnelle avant recherche média.

## Quand ne pas l'utiliser

Ne pas utiliser pour télécharger des B-rolls vidéo (utiliser search_stock_video_public).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research search_web_factcheck_press
```

## Consigne agent

Applique le skill 'Recherche Web & Presse' : lis .agents/skills/search-web-factcheck-press/SKILL.md. Utilise .venv-web-research\Scripts\python.exe tools/web_research_py.py web-search / web-extract et node tools/media-archive-search.mjs --provider wikipedia. En cas de 403/Cloudflare, bascule vers le navigateur CEF intégré (chrome_sites), jamais vers un navigateur externe.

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
