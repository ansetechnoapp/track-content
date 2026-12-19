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
