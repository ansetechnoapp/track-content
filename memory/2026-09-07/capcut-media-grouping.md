# Regroupement de l’inventaire média CapCut — 7 septembre 2026

## Contexte

Le studio CapCut de `track_content` devait présenter les vidéos réellement importées dans un brouillon CapCut. La correction a été appliquée à l’inventaire, à la sélection speech et au mapping des occurrences, sans modifier le fichier CapCut source.

## Symptôme observé

Le brouillon observé contenait 25 entrées dans `materials.videos`, et l’interface affichait donc une longue liste de cartes dans « Sélectionner la vidéo à traiter ». Ces entrées correspondaient à 12 références de `source-a.mp4`, 12 références de `source-b.mp4` et une référence de `intro-motion.webm`, placées sur trois pistes vidéo. Les pistes texte et les segments étaient des informations de timeline, pas des fichiers vidéo supplémentaires.

## Cause confirmée

CapCut conserve une référence interne et un UUID différent pour chaque occurrence d’un média sur la timeline. Le code regroupait auparavant ces références internes comme des médias indépendants. L’inspection du `draft_content.json` a confirmé que les 25 références se répartissaient sur seulement trois chemins physiques.

## Résolution

- `tools/capcut-project-service.mjs` regroupe uniquement par chemin normalisé réel et crée un `media-group-*` stable par fichier physique.
- Chaque groupe conserve ses `materialIds`, ses occurrences, ses pistes et ses positions source/timeline.
- `findCapcutMedia` résout le nouvel identifiant groupé ainsi que les anciens `mediaId` internes.
- `app/components/capcut-speech-studio.tsx` affiche une carte par fichier, le nombre d’occurrences et un panneau dépliable des segments, sans exposer les UUID par défaut.
- `tools/speech-removal-server.mjs` analyse une seule fois le fichier choisi, mappe toutes ses occurrences sur toutes les pistes correspondantes, fusionne les plages et bloque les catégories contradictoires.

## Prévention

Ne jamais dédupliquer les vidéos par nom, durée ou résolution seuls. Deux chemins physiques différents restent deux médias distincts, même si leurs noms sont identiques. Une sélection utilisateur porte sur le fichier source groupé ; les segments restent des détails d’occurrence. Les anciens identifiants doivent continuer à être résolus avant toute opération protégée par `draftId`, empreinte et preflight.

## Validation

- Le projet réel a été inspecté : 25 références internes deviennent 3 médias groupés, avec les comptages 12, 12 et 1.
- Les tests de service et de contrat ciblés passaient initialement à 11/11 ; les cas ajoutés pendant l’audit portent cette étape à 16/16. Le compte rendu d’audit du même jour fait foi pour la validation finale.
- `pnpm typecheck` passe.
- `pnpm lint` passe.
- `pnpm capcut:test` passe avec 27 tests.
- La suite complète de cette première correction passait à 160/160 tests, après fermeture contrôlée des scénarios qui exigent un brouillon CapCut modifiable ; elle a ensuite été rejouée à 162/162 après l’audit approfondi.

## Limites / risques

Le fichier de projet CapCut n’est pas nettoyé et ses 25 références internes restent intactes. Le contrôle visuel navigateur dépend du serveur local de l’application ; il ne doit pas conduire à fermer ou modifier CapCut si des changements non enregistrés sont ouverts.
