# Restructuration du pack de prompts Google Flow

## Contexte observé

Le pack du projet `00000003` réunissait le mode d’emploi, les choix visuels, neuf prompts d’images, le gabarit des images repères, neuf prompts vidéo et la liste de contrôle dans un seul `Prompts.md`. L’interface `/tools` lisait ce fichier racine seulement; un fichier très long était difficile à parcourir par étape.

## Cause confirmée

Le contenu et l’accès à l’interface étaient organisés autour d’un fichier unique, sans catalogue de documents d’étape.

## Résolution appliquée

- `Prompts.md` sert maintenant de sommaire et précise les choix confirmés, ceux à valider et l’ordre du travail.
- Le sous-dossier `project/00000003/Prompts/` contient le guide puis cinq fichiers d’étape numérotés : référence visuelle, prompts d’images, images repères, prompts vidéo, contrôle et retours.
- Les prompts source et consignes propres à chaque étape ont été répartis dans ces fichiers.
- Le service local expose les fichiers Markdown numérotés de ce sous-dossier en lecture seule. `/tools` affiche les étapes séparément, permet de copier le pack complet, un fichier ou un prompt individuel, et de télécharger chaque fichier.
- `project/AGENTS.md`, `Info.md` et `plan.md` décrivent les responsabilités et liens de cette organisation.

## Prévention à conserver

Pour un pack long, garder `Prompts.md` comme page d’entrée et ordonner les étapes dans `Prompts/` par préfixes numériques. Mettre à jour le sommaire et vérifier que l’interface fournit une action de lecture, copie et téléchargement par étape. Conserver les propositions visuelles marquées comme telles; ne pas transformer des choix inconnus en décisions.

## Validation

- `pnpm run typecheck` réussit; `node --check` réussit pour le service local et le superviseur de développement.
- Le service local redémarré répond pour `00000003` avec les six fichiers d’étape dans l’ordre; la page `Prompts.md` contient les liens vers ces étapes.
- `users.md` est toujours vide; aucune écriture n’y a été faite.

## Mise au point du 25 septembre 2026

La première réorganisation en étapes ne fixait pas le compte par clip et pouvait laisser croire que les neuf prompts image étaient partagés par tout le projet. Cette structure a été remplacée par neuf fichiers de scène, chacun contenant neuf prompts image et un prompt vidéo. Voir [la convention corrigée](../2026-09-25/scene-prompts-nine-frame-contract.md).
