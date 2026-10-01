# Repères d’effets sonores dans Track Content Desktop — 1 octobre 2026

## Contexte

Ajout d’une première logique de préparation des effets sonores au planificateur de production natif, après comparaison du besoin avec les fonctions annoncées par CapCut et l’état du code Track Content Desktop.

## Symptôme observé

- CapCut dispose d’une bibliothèque intégrée d’effets sonores, consultable depuis Audio, avec recherche, placement sur la timeline et réglages de volume/retouche.
- Track Content Desktop reconnaissait déjà les fichiers audio comme médias, mais le contrat de storyboard ne décrivait aucun effet sonore, son rôle, son timecode ni sa recherche.

## Cause confirmée

L’inventaire des médias et l’audio de narration existaient, mais `production_plan_v1` ne contenait que les visuels, textes, annotations et narrations des segments. Il n’existait pas de champ contractuel séparé pour les repères d’effets sonores.

## Résolution

- Ajout du contrat versionné `production_plan_v2` sans modifier la compatibilité de `production_plan_v1`.
- Chaque scène v2 exige maintenant une liste `sound_effects`, qui peut rester vide. Les cues déclarent catégorie, description, but éditorial, position/durée dans la scène, source prévue, nom de fichier exact pour un son fourni, niveau relatif de mix, fondus et termes de recherche.
- Le validateur borne chaque cue à sa scène, contrôle les fondus et identifiants, exige une entrée de recette et un nom de fichier pour l’audio déjà fourni et des mots-clés pour une recherche dans la bibliothèque CapCut.
- Les recettes de storyboard passent en version 3 et utilisent le nouveau contrat. Le profil hybride ajoute sa tâche de préparation des scènes et du son après classification des sources.
- Les plans v2 déjà enregistrés restent reprenables : le résolveur de recette restaure `production_plan_v1` pour leurs étapes existantes et écarte les nouvelles étapes du manifeste v3.
- La vue des résultats Desktop affiche les repères sonores et permet de copier les mots-clés. Le plan ne télécharge aucun son et n’écrit rien dans un brouillon CapCut.
- Documentation mise à jour dans `native/track-content-desktop/README.md`.

## Prévention

- L’agent propose des effets uniquement quand ils servent une intention de scène; la liste vide est valide.
- Le temps est mesuré depuis le début de chaque scène. Revoir les cues et leur mix dans CapCut avant placement.
- Privilégier une entrée audio déjà déclarée ou la bibliothèque intégrée de CapCut. L’automatisation de la bibliothèque ou l’écriture de la timeline demanderait un adaptateur distinct et une validation dédiée.

## Validation

- Aucun test ni compilation n’a été lancé pendant cette intervention.
- Aucune recherche de média, génération audio, écriture CapCut ou modification de projet existant n’a été exécutée.

## Limites / risques

- Il s’agit d’une préparation de sound design par scène; elle ne sélectionne, ne télécharge, ne préécoute et ne pose pas automatiquement un fichier audio.
- La durée et le niveau sont indicatifs et doivent être ajustés en écoutant le résultat monté.
