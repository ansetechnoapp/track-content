# Import local automatique du comparateur

## Faits observés

- La sélection d’un MP4 dans le navigateur crée une URL d’aperçu temporaire, mais le navigateur ne transmet pas le chemin Windows original.
- Le service local copie le fichier dans `work/comparison-media/<role>/` et doit retourner le chemin copié à Track Content.
- Un fichier B pouvait être copié avec succès tout en laissant dans le projet le libellé temporaire `Fichier choisi dans le navigateur`, ce qui bloquait la création CapCut.

## Cause confirmée

Le comparateur utilisait un libellé temporaire comme état de chemin pendant l’import. Si l’état était sauvegardé ou rechargé avant l’écriture du chemin retourné, l’aperçu restait visible mais le contrôle « Fichiers locaux » restait bloqué. Le fichier importé existait pourtant sur disque.

## Résolution appliquée

- Le chemin temporaire n’est plus enregistré : le chemin reste vide pendant la copie, puis reçoit uniquement le chemin local retourné par le service.
- Le composant affiche l’état de copie et l’erreur exacte par source.
- Au chargement, une source sans chemin mais avec un nom de fichier recherche automatiquement le dernier fichier copié dans son dossier A/B et le rattache au projet Studio.
- Une route locale GET permet cette reconnexion et vérifie à nouveau la vidéo avec FFmpeg.
- Les champs de chemin sont désormais gérés en lecture seule par l’application.
- Le contrôle « Droits d’usage », les champs de droits et leur blocage ont été supprimés du comparateur A/B. Les contrôles restants portent sur les sources, les fichiers, la structure, les textes, les paramètres, l’audio optionnel et l’intro optionnelle.

## Prévention à conserver

- Ne jamais considérer une URL d’aperçu navigateur comme un chemin CapCut.
- Ne jamais enregistrer le libellé temporaire dans le projet persistant.
- Conserver une reconnexion par rôle et nom de fichier pour réparer les imports interrompus ou rechargés.
- Garder l’erreur d’import visible dans l’interface.

## Validation réalisée

- Le fichier B déjà copié dans `work/comparison-media/b/` est retrouvé automatiquement par le nouveau service de reconnexion.
- `pnpm typecheck` réussi.
- ESLint ciblé réussi.
- Tests ciblés du comparateur, des routes et de la navigation : 29 réussis.
