# Pré-aperçu du repli D1 lorsque l’export navigateur est absent

## Contexte

Le 3 octobre 2026, le profil utilisateur a demandé à l’agent de trouver lui-même un moyen de fournir les données `/tools`, ne sachant pas exporter le stockage du navigateur.

## Faits observés

- Le relevé ciblé précédent des profils Edge, Chrome et Chromium n’a trouvé ni archive `track-content-browser-storage-export` ni IndexedDB `track-production-drafts-v2`; le dossier localhost inspecté appartenait à une autre application.
- Un instantané SQLite D1 local connu existe à `.wrangler/state/v3/d1/miniflare-D1DatabaseObject/faaf2b0445ab934c3aac48ddf0cdfade8f9bac050be98993748742cdd2cb05fb.sqlite`.
- Taille : 4 915 200 octets. Dernière écriture UTC : 2026-09-30 19:45:16.413. SHA-256 fichier : `C44A2EA7CF5CCF64A334F05D1852775A6425D5B7FECC1A5F7CEC40EA93BD5D22`.
- Le preview en lecture seule de l’application native installée, `d1-preview <source.sqlite>`, a produit l’empreinte métier `d0e168ef7877da39655d6459fe707fb81c42c2278b8ae52ddfd98cd64fbe84d3` : 7 projets, 7 liaisons CapCut sûres par titre exact/unicité, 0 lien bloqué, 0 conflit local, 7 nouveaux projets par rapport à la base Desktop cible.
- Les titres des 7 projets examinés : `2`, `0925`, `Maison dans la forêt`, `0927`, `0911`, `Le buffet du raton laveur`, `Formation Codex — prise en main en 1 minute`.
- Le preview ne copie rien et ne modifie ni le snapshot ni la base Desktop. Le binaire installé expose `d1-preview` et `browser-export-preview`; sa sortie demande la confirmation d’import dans l’interface Desktop. La CLI de ce binaire ne propose pas de commande de confirmation.

## Résolution et limites

Le profil navigateur n’a pas d’export réel récupérable selon l’audit précédent. Le D1 local fournit un chemin concret sans que l’utilisateur fabrique un fichier navigateur : il contient les documents projet et les liaisons qui peuvent être importés avec preview/confirmation Desktop.

Cette copie D1 date du 30 septembre. Elle ne prouve pas la présence des données exclusivement locales apparues ensuite : outils exécutés, résultats, médias, préférences ou drafts IndexedDB du navigateur. Le preview est prêt, mais l’import n’a pas été confirmé/appliqué; aucun fichier utilisateur n’a été modifié. Ne pas contourner l’étape de confirmation GUI en écrivant directement dans SQLite.

## Prévention et validation

- Réutiliser le snapshot D1 local comme solution par défaut tant que l’export navigateur réel reste absent; revalider sa date et son empreinte juste avant la confirmation.
- Si un futur export est fourni par un autre profil, le prévisualiser séparément puis l’importer avec son reçu d’idempotence; ne pas fusionner silencieusement localStorage/IndexedDB et D1.
- Validation réalisée : commande read-only `d1-preview` du binaire installé; 7 projets, 7 liens sûrs, 0 lien bloqué, 0 conflit, 7 nouveaux. L’import cible et les données browser-only restent non vérifiés.
