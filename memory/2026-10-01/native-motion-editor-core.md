# Éditeur Motion natif — cœur d’édition

## Contexte

Le 1 octobre 2026, le portage du module Motion de `/tools` vers Track Content Desktop a ajouté un éditeur egui project-scoped et un contrat CLI v1.

## Symptôme observé

Le catalogue natif couvrait le nom du module mais pas encore l’édition des 53 séquences, les réglages associés ni les médias du montage.

## Cause confirmée

Le composant web `app/components/motion-studio.tsx` expose 53 séquences et plusieurs contrôles d’animation; un simple raccourci vers les recettes ne représentait donc pas le flux d’édition.

## Résolution

- Ajout d’un catalogue embarqué issu des 53 séquences, des champs dynamiques, palettes, polices, formats, modes de fond et d’animation.
- Ajout d’un brouillon natif validé et persisté par `projectId`, avec montages ordonnables, import de configuration web/Desktop et références de médias copiées dans le stockage Desktop avec SHA-256.
- Ajout d’un aperçu egui animé et d’un export JSON atomique en artefact/opération SQLite.
- Ajout de la CLI fermée `motion catalog`, `motion show`, `motion validate` et `motion export`, avec schéma strict et contrôle de révision/médias.
- Documentation de la portée partielle dans le README et la matrice de parité.

## Prévention

Garder le catalogue aligné sur les templates source. Lier les demandes d’export au projet et à sa révision; ne jamais présenter l’aperçu générique comme le rendu spécialisé d’une séquence.

## Validation

- Suite Rust : 83 tests réussis, aucun échec.
- `motion catalog` via l’exécutable natif a retourné 53 séquences et les clés attendues du catalogue v1.
- `pnpm run scripts:doctor` : 76 scripts agents, 5 raccourcis et 60 commandes pnpm valides.
- `git diff --check` sans erreur de whitespace; Git a émis uniquement des avertissements de conversion LF/CRLF.

## Limites / risques techniques

Le rendu WebM spécialisé des séquences, le workspace vidéo Remotion, l’écoute/lecture média intégrée, le raccordement Motion → CapCut et la validation GUI/installeur restent à faire. L’export Motion actuel produit une configuration JSON, pas une vidéo; cette tranche ne marque aucun module comme complet.
