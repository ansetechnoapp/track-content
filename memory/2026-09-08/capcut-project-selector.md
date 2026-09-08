# Sélecteur compact des projets CapCut — 8 septembre 2026

## Contexte

- Refonte de l’outil Paroles et humains dans le Studio Track Content.
- Objectif initial : remplacer la grande section « SÉLECTION CAPCUT » par un sélecteur compact proche du contexte Studio.

## Symptôme observé

- La sélection des projets CapCut occupait une section complète avant le choix du média, avec une grille répétitive et une recherche éloignée de l’action de session.
- La recherche, les filtres et les actions de liaison étaient disponibles, mais la proximité avec « ＋ Nouvelle session vidéo » rendait la sélection ambiguë : le projet Studio actif, la source CapCut et le résultat CapCut semblaient être la même entité.

## Cause confirmée

- `app/components/capcut-speech-studio.tsx` rendait directement la bibliothèque complète dans `ccs-project-library`.
- Le projet actif, la recherche, les filtres et les contrôles de liaison étaient répartis dans cette bibliothèque au lieu d’être regroupés dans le contexte d’outil. Le sélecteur ne suivait pas automatiquement le brouillon CapCut lié au changement de projet Studio.

## Résolution

- Ajout d’un composant `CapCutProjectSelector` dans `app/components/capcut-speech-studio.tsx`.
- Le sélecteur affiche le projet Studio de destination, le résultat CapCut lié, la source CapCut sélectionnée, la recherche par nom/chemin/identifiant, les filtres Tous/Traités/Non traités, l’actualisation et les états vides/erreurs.
- Les actions de liaison et de détachement restent visibles dans le panneau et continuent d’utiliser les contrôles d’unicité et de titre exact existants.
- La grande section `SÉLECTION CAPCUT` a été retirée du flux principal ; le panneau média devient la première surface de travail après la barre de contexte.
- Le changement de projet Studio ouvre automatiquement son lien CapCut canonique par `draftId`; un projet CapCut choisi manuellement est présenté comme source et ne devient jamais automatiquement le résultat.
- Le bouton « ＋ Nouvelle session vidéo » a été remplacé par « Changer de source » avec confirmation lorsqu’une opération est engagée. L’écran initial propose explicitement « Utiliser un projet CapCut existant » ou « Créer depuis une vidéo ».
- Une opération sur un projet existant crée une copie CapCut finale portant exactement le titre du projet Studio actif; aucun renommage Studio implicite n’est exécuté.
- Ajout des styles responsive et sombre dans `app/globals.css`. Le mode non intégré conserve aussi un sélecteur dans sa barre supérieure.

## Prévention

- Une sélection de projet CapCut doit rester proche du contexte Studio mais doit distinguer visiblement la destination, la source et le résultat.
- Conserver la recherche par identifiant exact et les messages de blocage de liaison ; ne jamais réintroduire un rapprochement par chemin ou titre approximatif.
- Ne jamais remplacer une liaison Studio existante par une sélection temporaire. Une sélection par titre identique rend une liaison admissible, mais la liaison reste explicite et contrôlée par `draftId`.

## Validation

- `pnpm typecheck` réussi.
- ESLint ciblé sur `app/components/capcut-speech-studio.tsx` réussi sans erreur.
- `pnpm build` réussi.
- Contrats ciblés après la refonte : 27/27 tests réussis.
- `pnpm typecheck` réussi.
- ESLint ciblé sur `app/components/capcut-speech-studio.tsx` et `app/components/unified-studio-shell.tsx` réussi.
- `git diff --check` réussi ; les avertissements restants concernent les fins de ligne déjà suivies par Git.

## Limites / risques

- La liste dépend toujours du service CapCut local `127.0.0.1:8789` et de l’inventaire réel présent sur cette machine.
- La sélection d’un projet ne choisit pas automatiquement un média ; le média doit rester explicitement sélectionné pour respecter l’isolation `draftId`/`mediaId`.
- La vérification navigateur complète reste à rejouer après redémarrage de l’interface locale; aucun projet CapCut réel n’a été écrit pendant cette refonte.
