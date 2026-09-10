# Cycle CapCut A → B → deux plans — 9 septembre 2026

## Faits observés

- Les cinq premières secondes du montage restent volontairement réservées au texte sur fond noir.
- Dans le brouillon CapCut observé, le premier grand plan A utilisait A[0–3], mais le premier grand plan B utilisait B[3–6].
- Les segments non actifs étaient matérialisés sur l’autre piste avec `visible: false`, ce qui produisait des blocs sombres dans CapCut et masquait des portions qui devaient encore être montrées.
- Les durées réelles observées sont d’environ 60,07 s pour A et 74,67 s pour B.

## Cause confirmée

La timeline avançait un curseur commun de trois secondes à chaque bloc, y compris pour une source qui n’était pas affichée. Le premier cycle sautait donc les intervalles nécessaires : A[0–3], B[3–6], puis A[6–9] + B[6–9].

## Résolution appliquée

- Le modèle conserve `0–5 s` pour le texte.
- Chaque cycle vidéo suit `A grand plan → B grand plan → deux plans`, avec des blocs de 3 s.
- Les curseurs A et B sont indépendants : A avance dans son grand plan, B avance dans son grand plan, puis les deux avancent ensemble dans le plan partagé.
- Le premier cycle est maintenant A[0–3], B[0–3], puis A[3–6] + B[3–6].
- Les clips inactifs ne sont plus écrits comme des doublons cachés sur l’autre piste ; seuls les clips réellement visibles sont matérialisés.
- Quand une source finit, le reste de l’autre source est ajouté en grand plan, avec un dernier bloc partiel si nécessaire.
- L’interface et le plan Markdown expliquent désormais cette progression par curseurs indépendants.

## Prévention

Toute modification future de la cadence doit vérifier séparément `sourceAStartSeconds` et `sourceBStartSeconds` pour chaque layout. Un plan plein écran ne doit pas avancer la source qui n’est pas affichée. Les tests doivent contrôler à la fois les offsets source, les positions CapCut et l’absence de clips `visible: false` générés pour les blocs inactifs.

## Validation

- Tests ciblés domaine + service CapCut : 18/18 réussis.
- `pnpm typecheck` : réussi.
- Lint ciblé : réussi.
- `pnpm test` : build réussi et 204/204 tests réussis.
- Pour A=60,07 s et B=74,67 s, la nouvelle timeline vidéo dure 104,74 s avant les 5 s de texte et les 8 s de textes finaux, soit 117,74 s au total.
- Aucun projet CapCut réel n’a été écrit pendant cette correction ; le brouillon ouvert reste intact.
