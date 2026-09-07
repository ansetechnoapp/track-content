# Audit senior du regroupement média CapCut — 7 septembre 2026

## Contexte

Audit de la correction du sélecteur « Sélectionner la vidéo à traiter » et de son intégration speech/CapCut. L’objectif était de vérifier que l’interface représente les fichiers physiques, que les anciennes références restent compatibles et que le mapping ne crée pas de séparation ambiguë. Aucun fichier de projet CapCut n’a été réécrit.

## Symptôme observé

Le regroupement principal était correct pour le projet observé : 25 références internes devenaient 3 cartes, soit `source-a.mp4` avec 12 occurrences, `source-b.mp4` avec 12 occurrences et `intro-motion.webm` avec 1 occurrence. L’audit a toutefois identifié plusieurs défauts latents de compatibilité et de sécurité du mapping : anciens champs `material_id`, alias de chemins Windows, identifiants legacy ambigus, affichage d’une piste fictive en cas de métadonnée manquante et tolérance excessive lors du conflit de catégories.

## Cause confirmée

- La résolution des chemins de timeline utilisait uniquement `material.id`, alors que des brouillons CapCut plus anciens peuvent référencer `material.material_id`.
- La normalisation de chemin ne supprimait pas encore les alias Windows étendus `\\?\\` et les segments `..`, ce qui pouvait empêcher le regroupement d’un même fichier.
- Une ancienne référence pouvait correspondre à plusieurs groupes ; la choisir silencieusement aurait pu traiter le mauvais fichier.
- Un brouillon peut exposer plusieurs alias (`id`, `material_id`, `unique_id` ou identifiant local) pour un même média ; ne considérer que le premier alias pouvait perdre des occurrences.
- Le résumé de sélection affichait « 1 piste » lorsque les pistes n’étaient pas identifiables.
- Le contrôle de catégories autorisait un recouvrement contradictoire inférieur à une tolérance de 1 ms au lieu d’exiger une absence de recouvrement réel.
- Le mapping pouvait encore retomber sur toutes les pistes vidéo lorsqu’un chemin source connu n’avait aucune correspondance, ce qui risquait d’associer des plages au mauvais fichier.
- Deux ouvertures rapides de projets CapCut pouvaient théoriquement appliquer la réponse arrivée en dernier sans vérifier qu’elle correspondait encore au projet demandé.
- Le titre principal des cartes reprenait le long nom éditorial CapCut au lieu du nom du fichier physique, ce qui conservait une ambiguïté visuelle malgré le regroupement technique.

## Résolution

- `tools/capcut-project-service.mjs` résout les identifiants de timeline via `rawMaterialId`, normalise les chemins Windows (`/`, `\\?\\`, `..`, séparateurs finaux), conserve les groupes par chemin physique et refuse les anciennes références ambiguës.
- Le service accepte désormais tous les alias d’identifiant CapCut pertinents, conserve `trackId` et `segmentId` dans chaque occurrence et invalide un alias partagé entre deux chemins physiques.
- Le mapping ne retient désormais que les pistes qui contiennent le chemin physique demandé ; il ne fait un parcours de toutes les pistes que lorsqu’aucun chemin n’est connu.
- `tools/speech-removal-server.mjs` canonicalise un ancien `sourceMediaId` vers le `mediaId` groupé lors de la sauvegarde, conserve l’isolation `draftId`, et bloque tout recouvrement positif entre catégories visuelles différentes.
- `app/components/capcut-speech-studio.tsx` n’affirme plus une piste inexistante : il affiche « piste non identifiée » lorsque nécessaire. La carte, les occurrences et le bouton de sélection restent séparés ; un garde de requête empêche une réponse de projet obsolète d’écraser la sélection courante. Les messages de sélection et la zone d’analyse reprennent aussi le nom du fichier physique en priorité.
- La carte affiche maintenant le nom physique (`fileName`) en premier et le nom CapCut en secondaire ; l’ordre des fichiers à occurrences égales suit le nom physique.
- Les tests couvrent maintenant les alias Windows, `material_id`, les anciens identifiants, les chemins homonymes distincts, le multi-piste, la fusion et le conflit.

## Prévention

L’identité d’un fichier vidéo est son chemin normalisé réel. Le nom, la durée, la résolution, le segment, la piste et l’UUID interne sont des attributs ou des occurrences, jamais une identité physique suffisante. Toute référence legacy doit être résolue de manière unique avant une analyse, un preflight ou une écriture. Toute catégorie contradictoire avec recouvrement temporel positif doit bloquer le preflight.

## Validation

- Test ciblé service + contrat : 16/16.
- `pnpm typecheck` : réussite.
- `pnpm lint` : réussite.
- `pnpm test` : build réussi, 162/162 tests réussis.
- `pnpm capcut:test` : 27/27 tests réussis.
- Contrôle navigateur sur le brouillon réel : 3 cartes visibles avec le fichier physique en titre, comptages 12/12/1, aucune vidéo sélectionnée automatiquement ; le panneau de la carte à 12 occurrences expose les 12 segments et leurs timecodes.

## Limites / risques

Les 25 références internes restent intactes dans CapCut. Le traitement multi-piste est représenté et mappé par l’application, mais l’écriture finale reste soumise aux protections existantes : CapCut fermé, empreinte, preflight, sauvegarde et restauration.
