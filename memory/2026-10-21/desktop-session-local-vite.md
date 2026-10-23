# Session Desktop locale au démarrage Vite

## Contexte

Le 21 octobre 2026, correction de l’écran Voix du projet actif `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`. Le serveur de développement local attendu par l’API Desktop utilise Vite 8.2.2, Vinext et Tailwind CSS 4.2.1.

## Symptôme observé

La capture montrait `Session Desktop locale indisponible : error sending request for url (http://127.0.0.1:3100/api/desktop/session)`. Avant le démarrage supervisé, une requête directe à cette URL échouait car aucun serveur n’écoutait sur le port 3100.

## Cause confirmée

`app/globals.css` importait Tailwind sans base de détection explicite. Tailwind partait du dossier courant, à la racine du dépôt, où le `target/` généré n’est pas ignoré par `.gitignore`. La trace Vite restait sur le chargement de `app/globals.css`; après limitation de la base à `app/`, sa transformation s’est achevée en 10,045 ms et Vite a poursuivi l’initialisation. Le serveur ne pouvait donc pas encore répondre à l’API de session.

Vite surveillait aussi des contenus locaux sans rapport avec l’application web : les environnements `.venv-*`, les sorties générées à la racine et l’arbre Rust sous `native/`.

## Résolution

- `app/globals.css` importe désormais Tailwind avec `source(".")`, relatif au fichier CSS et limité au dossier `app/`.
- `vite.config.ts` ignore les environnements virtuels et sorties volumineuses à la racine, ainsi que `native/**` dans le watcher.
- Le serveur a été lancé avec `node tools/dev-local.mjs --desktop-managed`.

## Prévention

Conserver la base Tailwind limitée aux sources de l’application dans `app/`. Garder les environnements, caches, sorties et sources natives hors du watcher Vite.

## Validation

- La transformation de `app/globals.css` a terminé en 10,045 ms; le scan Vite des dépendances a ensuite terminé en 37,582 ms.
- `GET http://127.0.0.1:3100/api/desktop/session` a répondu `200`, avec `persistence.ready: true` et `mode: "local-development"`.
- Après retour vers `module:voice`, une capture native affichait le module Voix sans le message rouge de session locale.
- Aucun test automatisé n’a été exécuté.

## Limites / risques

Le panneau « À écouter et valider » affichait encore son indicateur de chargement. Le choix vocal visible restait en attente de décision et n’a été ni validé ni écarté.
