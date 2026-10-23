# Décision sur les paliers de rendu

Date : 18 octobre 2026.

## Demande et faits observés

L'utilisateur a demandé de définir la répartition des rendus de travail entre 144p, 240p et 360p pour tout le projet, puis une sortie finale en 1080p60. Il a confié le choix des usages à l'agent.

Lecture du runner `tools/canvas-webcodecs-render.mjs` : les seules qualités vidéo acceptées sont `preview` et `final`; l'aperçu applique un facteur 0,5 et exige deux côtés d'au moins 360 pixels. La sortie finale reprend le manifeste; sa validation admet plusieurs cadences. Le guide vidéo décrivait bien cet ancien comportement. Aucun profil automatique correspondant à la nouvelle demande n'a été constaté dans ce runner.

## Point technique et décision

La formulation « convertir la vidéo finale » pouvait conduire à agrandir un aperçu compressé. Cette opération ne restaure pas les détails du dessin et des médias d'origine. La politique distingue donc les sorties de travail du recalcul de livraison depuis les sources, et prévoit une vérification du master à sa définition réelle.

La règle permanente, avec les usages des paliers, le format vertical, la cadence, les contrôles et la conservation des sources, est dans [03 — Résolution des rendus de travail et du rendu final](../agents/03-video-capcut-medias.md#résolution-des-rendus-de-travail-et-du-rendu-final). Elle n'est pas dupliquée ici.

## Modifications et prévention

- Ajout de la politique au fichier propriétaire 03.
- Ajout d'un pointeur dans le contrat moteur 08 et l'index thématique.
- Ajout au guide vidéo d'un avertissement factuel sur les options réellement disponibles et la nécessité d'adapter le contrat avant le prochain rendu concerné.
- Maintien des fichiers historiques et des modifications préexistantes du dépôt.

## Validation et limites

Relecture de la règle et contrôle des liens locaux ajoutés; contrôle de whitespace par `git diff --check` sur les documents concernés. Aucun runner modifié, aucun test d'encodage ni rendu lancé; l'application automatique des profils reste à implémenter. Cette intervention répond à la demande de créer une règle et ne prouve aucun gain de temps mesuré.
