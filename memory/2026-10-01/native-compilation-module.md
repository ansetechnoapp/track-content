# Module Compilation native — append au brouillon lié — 1 octobre 2026

## Faits observés

- `/tools?tool=compilation` apporte le choix et l’ordre des médias, trois modèles modifiables, quatre durées et un nom de sortie.
- Le service partagé `tools/capcut-compilation-service.mjs` garde le mode historique `copy` par défaut pour le web. Le runner Desktop sélectionne explicitement `append-current`.
- La timeline directe garde le nom du projet CapCut et ses pistes/matériaux existants, puis ajoute une piste vidéo à la fin de la timeline. Le nom saisi par l’utilisateur devient le nom de cette piste.
- Les instructions actuelles du projet exigent une nouvelle piste dans le brouillon exact déjà lié. Les anciennes notes qui décrivaient la création d’une copie pour cette action native sont donc dépassées; elles restent exactes uniquement pour l’ancien parcours web.

## Résolution

- Le runner vérifie le `projectId`, le `draftId` unique et les titres Studio/CapCut exacts, CapCut fermé, le bail partagé `capcut-write`, la RAM/CPU et l’espace nécessaire à la sauvegarde.
- Avant la première écriture, le service sauvegarde dans les données Desktop les fichiers de timeline reconnus et `draft_meta_info.json` quand il existe. Les destinations sont confinées au dossier CapCut reconnu et les chemins relatifs sont vérifiés.
- Le service revalide CapCut fermé, l’identité/chemin du brouillon et la liaison SQLite avant écriture et validation. Il écrit les timelines en miroir, ajoute les métadonnées vidéo, puis confirme que les pistes précédentes et les miroirs sont intacts.
- Le runner garde la sauvegarde jusqu’à la vérification du reçu. Une erreur, une annulation ou un arrêt avant validation restaure la sauvegarde; si la restauration échoue, le job conserve son dossier de reprise et empêche une nouvelle écriture jusqu’à récupération.
- L’écran egui décrit l’ajout au brouillon lié, affiche la piste et permet de copier le reçu. Il n’invite plus à relier une copie.

## Prévention

- Garder `append-current` réservé au runner natif et laisser le mode web par défaut inchangé.
- Ne pas inscrire un résultat comme terminé avant la vérification de la liaison, des pistes conservées, de la piste ajoutée et des miroirs.
- Ne jamais lancer cette écriture sur le vrai brouillon de l’utilisateur pendant les tests; utiliser des dossiers CapCut synthétiques.
- Une restauration incomplète reste bloquante et doit être reprise depuis la sauvegarde persistée avant tout autre ajout.

## Validation réalisée

- `pnpm exec node --test tests/capcut-compilation-native-runner.test.mjs` : 5 réussis, 0 échec. Les tests couvrent la liaison exacte, la préservation du titre/pistes, la piste nommée et la restauration de timelines/métadonnées d’un brouillon synthétique.
- `pnpm exec node --check` sur le service et le runner : réussi.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 4` : 98 réussis, 0 échec, 1 ignoré.
- Aucun brouillon CapCut réel n’a été modifié. Le paquet r9 contient le runner Compilation et son smoke général est passé; l’action depuis la GUI sur une copie CapCut reste à valider.

## Limites

La parité des 18 modules n’est pas terminée. Le parcours natif Animation des captures et le miroir de Variations visuelles écrivent encore dans une copie et doivent être audités selon la même exigence append-only. La transition `transition` du modèle Compilation ne crée toujours pas d’effet de transition propriétaire CapCut.
