# Recentrage de l’outil Paroles et humains sur les brouillons CapCut — 6 septembre 2026

## Contexte

- Révision de l’outil « Repérer les paroles et les humains » pour qu’un brouillon CapCut réel soit l’unique entité manipulable.
- Choix utilisateur confirmé : nettoyage radical des espaces speech autonomes et redirection de l’ancien parcours V1 vers le studio CapCut.

## Symptôme observé

- La page mélangeait neuf brouillons CapCut réels avec dix espaces `speech-*` locaux, des copies de rush et une section d’historique indépendante.
- L’interface pouvait afficher et sélectionner des fiches speech sans brouillon CapCut réellement associé.
- Le parcours V1 montait encore `SpeechRemover`, ce qui conservait un accès au modèle autonome.

## Cause confirmée

- `/api/speech/projects` servait de stockage principal à `CapCutSpeechStudio`, alors que `/api/capcut/control/projects` était la source réelle des brouillons CapCut.
- L’association reposait sur des états locaux et des chemins/noms historiques ; aucun registre de l’outil n’était indexé par `draftId`.
- L’unique écriture CapCut vérifiée de l’ancien espace `speech-mtagsur2-09cf478b82` ciblait le chemin disparu `0826`, mais sa sauvegarde restait présente.

## Résolution

- Ajout d’un état Paroles + humains sous `work/capcut-control/speech-state`, indexé par le `draftId` exact ; aucun rattachement par nom ou durée.
- Ajout des routes CapCut liées au brouillon : état, analyse, preflight, apply, restore, source et création atomique depuis un rush importé.
- Ajout de la création atomique d’un vrai brouillon CapCut avec copie du rush dans le projet, index CapCut et rollback du dossier/index en cas d’échec.
- L’interface affiche une seule bibliothèque de brouillons CapCut, le filtre `Tous / Traités / Non traités`, l’historique dans le détail et le badge `TRAITÉ PAR PAROLES & HUMAINS` uniquement après `apply` vérifié.
- Suppression des trois bibliothèques autonomes et des libellés d’espace ; V1 monte maintenant `CapCutSpeechStudio` comme alias.
- Migration contrôlée exécutée par `tools/migrate-capcut-speech-spaces.mjs --apply` : les dix dossiers `speech-*`, `active-project.json`, copies média et exports autonomes ont été supprimés ; l’opération `separate` vérifiée a été conservée dans `work/capcut-control/history.json` comme preuve orpheline avec `draftId: null` ; la sauvegarde `0826.capcut-backup-20260826-204650` a été conservée hors de la zone supprimée.
- La bibliothèque de sélection a été compactée : les cartes n’imposent plus une grande hauteur, le chemin local et le compteur d’écritures ne sont plus affichés dans la liste, et le bouton de sélection reste discret à droite ; le détail de travail reste sous la bibliothèque.
- Complément d’interface : la bibliothèque est maintenant réduite à un bandeau de sélection, sans légende ni explication répétée, avec trois colonnes sur grand écran, des cartes en deux lignes et sans bouton de création dupliqué ; la création reste disponible dans le travail situé dessous.

## Prévention

- Toute opération de l’outil exige un `draftId` CapCut détectable au moment de l’appel.
- Une analyse seule reste `untouched`/`analyzed` et ne pose jamais le badge traité ; seul un `apply` vérifié le fait.
- Les anciennes routes de création et de liste speech retournent `CAPCUT_MIGRATION_REQUIRED` (410) ; aucun nouveau projet speech autonome ne doit être créé.
- Un brouillon déplacé reste lisible uniquement s’il est retrouvé avec le même `draftId`; aucune réassociation automatique par nom, durée ou chemin.
- La migration est relançable sans recréer les données supprimées et ne vise que `work/speech-projects`.

## Validation

- Rapport dry-run puis migration appliquée : 10 dossiers supprimés, pointeur supprimé, une preuve `speech-human` conservée, sauvegarde CapCut confirmée présente.
- L’API redémarrée retourne 9 brouillons CapCut réels ; le premier état est `untouched`, avec un `draftId` et un chemin CapCut cohérents.
- `GET /api/speech/projects` retourne 410 avec `CAPCUT_MIGRATION_REQUIRED`.
- Tests de service : création d’un brouillon CapCut réel détectable par `draftId`, inventaire et métadonnées valides.
- `pnpm typecheck`, ESLint ciblé, `pnpm build` et `pnpm test` réussis (145 tests, aucun échec) ; le contrôle navigateur confirme l’alias V1, la bibliothèque réelle et les filtres.
- Audit senior complémentaire : le lint avait relevé des fonctions de création/liste autonomes encore mortes et une restauration de métadonnées qui appelait un import absent. Les fonctions mortes ont été retirées, l’import et le rollback ont été corrigés, les anciennes routes de projet/export speech renvoient maintenant `CAPCUT_MIGRATION_REQUIRED`, et les écritures vérifient l’empreinte du rush ainsi que la concordance `draftId`/chemin.
- Contrôle navigateur après compactage : 9 brouillons réels restent sélectionnables, chaque ligne tient sur une hauteur réduite, le bouton conserve une sémantique `button`, et le parcours inférieur `Importer / Analyser / Préparer CapCut` reste visible immédiatement après la liste.
- Validation du compactage complémentaire : `pnpm typecheck` et `pnpm build` réussis ; la grille conserve un repli à deux puis une colonne selon la largeur et le formulaire inférieur reste inchangé fonctionnellement.

## Limites / risques

- Le nettoyage radical ne permet pas de restaurer les dix espaces speech supprimés ; seule la sauvegarde CapCut historique existante est conservée.
- L’ouverture et l’écriture restent soumises à CapCut fermé, aux miroirs de timeline et à la disponibilité locale de FFmpeg/Whisper/détection humaine.
- La détection des brouillons dépend toujours des dossiers et métadonnées CapCut présents sur cet ordinateur.
