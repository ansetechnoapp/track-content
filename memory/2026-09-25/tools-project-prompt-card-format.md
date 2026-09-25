# Format des cartes de prompts dans `/tools`

## Contexte

Le 25 septembre 2026, le dossier `00000004` a été préparé pour une vidéo de formation Codex d’une minute.

## Symptôme observé

Les huit fichiers de scène contenaient chacun 12 descriptions d’images et un prompt vidéo, mais `/tools` affichait zéro prompt dans son compteur.

## Cause confirmée

Le lecteur de dossiers reconnaît les cartes uniquement sous forme de sections `### FRAME-xx` et `### CLIP-xx`, chacune suivie d’un bloc de code clôturé. Le plan de progression est lu depuis les lignes de tableau dont la première cellule est un nombre; les tables à trois colonnes ne produisent aucune étape.

## Résolution

- Conversion des 96 prompts image et 8 prompts vidéo en cartes `FRAME-xx` / `CLIP-xx` avec blocs de code.
- Conversion de la progression en sept lignes numérotées avec une colonne d’état finale.

## Prévention

Pour `/tools`, conserver un fichier par scène, écrire chaque prompt dans une section Markdown `###` distincte avec son propre bloc de code, préfixer les titres d’image par `FRAME-` et le titre vidéo par `CLIP-`. Écrire les étapes sous forme de lignes de tableau à quatre cellules minimum avec le numéro en première cellule et l’état dans la dernière.

## Validation

Le serveur local de dossiers renvoie huit fichiers de scène, 96 cartes image, 8 cartes vidéo et 7 lignes d’étape. L’audit des dossiers retourne 4 dossiers Studio, 4 projets Studio, 22 entrées CapCut, l’identifiant suivant `00000005` et aucune erreur.

## Limites

Les images, la voix, la musique et le MP4 n’ont pas encore été produits. L’adaptateur CapCut disponible couvre la série 9.2.x; le brouillon courant est en 9.5.0 et aucun chemin de montage CapCut compatible n’est exposé à la session.
