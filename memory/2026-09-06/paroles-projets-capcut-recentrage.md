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
- Les contrôles historiques de cette première étape ont validé `pnpm typecheck`, ESLint ciblé, `pnpm build` et 145 tests ; la validation finale de la séparation des identités est consignée ci-dessous.
- Audit senior complémentaire : le lint avait relevé des fonctions de création/liste autonomes encore mortes et une restauration de métadonnées qui appelait un import absent. Les fonctions mortes ont été retirées, l’import et le rollback ont été corrigés, les anciennes routes de projet/export speech renvoient maintenant `CAPCUT_MIGRATION_REQUIRED`, et les écritures vérifient l’empreinte du rush ainsi que la concordance `draftId`/chemin.
- Contrôle navigateur après compactage : 9 brouillons réels restent sélectionnables, chaque ligne tient sur une hauteur réduite, le bouton conserve une sémantique `button`, et le parcours inférieur `Importer / Analyser / Préparer CapCut` reste visible immédiatement après la liste.
- Validation du compactage complémentaire : `pnpm typecheck` et `pnpm build` réussis ; la grille conserve un repli à deux puis une colonne selon la largeur et le formulaire inférieur reste inchangé fonctionnellement.

## Complément — séparation définitive Studio ↔ CapCut

### Contexte

- L’ancien écran confondait projet Studio, brouillon CapCut, média source et session d’analyse. Le contrat retenu est désormais : projet Studio principal, brouillons CapCut liés par `draftId`, puis un média vidéo explicitement choisi par `mediaId`.

### Cause confirmée

- Le chemin local pouvait servir de pseudo-identité et le premier média du brouillon pouvait être repris implicitement. Cela rendait une analyse ou une écriture ambiguë dès qu’un brouillon contenait plusieurs vidéos.

### Résolution

- `ContentProductionProject` passe au schéma 3 et migre les projets existants vers `capcutDrafts: []`. Chaque lien contient uniquement `draftId`, libellé, date et relation ; à cette étape historique, plusieurs brouillons étaient permis par projet Studio, mais un brouillon ne pouvait pas être relié automatiquement à deux projets.
- La route Studio persiste séparément `projectId`, `capcutDraftId` et `capcutMediaId`. Le shell transmet explicitement le contexte Studio, les brouillons liés et les actions de liaison/déliaison/création.
- L’inventaire CapCut expose pour chaque média un `mediaId`, nom, durée, résolution, chemin abrégé, occurrences et pistes. L’analyse, le preflight, l’apply et la restauration refusent désormais le fallback vers le premier média et vérifient le média enregistré côté serveur.
- Une vidéo sans brouillon crée seulement une session temporaire limitée à 250 Mo, avec expiration et nettoyage. L’analyse précède la création du brouillon ; cette création est idempotente par `sessionId`. Un échec de liaison Studio laisse le brouillon CapCut disponible et récupérable.
- Les routes autonomes historiques sont conservées en `410 CAPCUT_MIGRATION_REQUIRED`. Les sauvegardes, historiques et `comparison.capcutDraftId` restent séparés pour ne pas casser l’historique comparateur.
- Les tests couvrent la migration, plusieurs liens, l’inventaire multi-média, la sélection du second média, l’absence de fallback, la persistance URL/session, la session temporaire, la création idempotente, la reprise après liaison, les empreintes et les garde-fous preflight/apply.

### Prévention

- Aucun chemin reçu par le navigateur ne suffit désormais à autoriser une analyse ou une écriture : le serveur résout le chemin depuis `draftId + sourceMediaId` et invalide analyse/preflight dès que le média change.
- L’interface affiche toujours le projet Studio, le brouillon CapCut et le média traité comme trois identités différentes ; aucun média n’est choisi silencieusement.

### Audit senior et corrections automatiques

#### Symptômes et risques confirmés

- Deux clics rapides sur « créer le brouillon » pouvaient entrer en concurrence avant que le premier appel ait écrit son état de session.
- Après création CapCut, une panne pendant l’écriture de l’état Studio pouvait laisser l’utilisateur sans preuve exploitable que le brouillon existait déjà.
- La réponse d’état speech ne renvoyait pas encore un contrat complet pour le média choisi, l’analyse, l’historique et la dernière opération.
- Le navigateur pouvait fournir un `sourceMediaId` différent de celui utilisé lors de l’analyse, ce qui devait être refusé explicitement par le serveur.
- L’état visuel de création du brouillon n’exposait pas les étapes `draft-creation-pending` et `draft-created` prévues par la machine de workflow.

#### Corrections appliquées

- Ajout d’un verrou serveur par `sessionId` autour de la création d’un brouillon temporaire : les doubles clics et tentatives parallèles sont sérialisés.
- Écriture du marqueur d’idempotence immédiatement après la création CapCut et avant la mise à jour de l’état speech ; une reprise répare l’état manquant au lieu de créer un second brouillon.
- En cas d’échec de liaison Studio, le brouillon CapCut est conservé et l’interface affiche « Brouillon CapCut créé — liaison au projet studio à terminer ».
- La réponse `GET /speech` expose désormais `selectedMedia`, `analysis`, `history` et `lastOperation` avec le brouillon et son état.
- Le preflight et l’apply refusent un `sourceMediaId` qui ne correspond pas au média enregistré dans l’analyse persistée.
- L’interface représente explicitement `draft-creation-pending` et `draft-created` dans sa machine d’états.

#### Fichiers concernés

- `tools/speech-removal-server.mjs` : verrou par session, reprise idempotente, contrat d’état enrichi et validation `sourceMediaId`.
- `app/components/capcut-speech-studio.tsx` : contrat de réponse enrichi, états de création visibles et message de reprise après liaison partielle.
- `tests/speech-automation-contract.test.mjs` : contrats de régression pour le verrou, le média sélectionné et les refus de média incohérent.

#### Validation

- `pnpm typecheck` : réussi.
- `pnpm lint` : réussi sans erreur.
- `pnpm build` : réussi.
- `pnpm test` : 152/152 réussis.
- `pnpm capcut:test` : 27/27 réussis.
- Aucun brouillon CapCut de production n’a été modifié pendant les tests ; les fixtures et copies temporaires restent utilisées.

### Validation finale

- Validation finale verte : `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` avec 152/152 tests et `pnpm capcut:test` avec 27/27 tests. Trois contrats d’interface obsolètes ont été alignés sur le store Redux et les sélecteurs actuels ; aucun garde-fou CapCut n’a été retiré.
- La vérification navigateur a démarré le serveur de production local, mais `/studio` redirige vers `/signin-with-chatgpt?return_to=%2Fstudio`, route locale absente qui répond 404. Aucun contournement d’authentification et aucune écriture dans un brouillon CapCut de production n’ont été effectués.

### Complément — vocabulaire visible

#### Contexte

- L’interface affichait « brouillon CapCut » alors que l’utilisateur sélectionne et modifie une timeline CapCut locale réelle.

#### Décision

- Les titres, recherches, états, boutons, messages, médias et historiques visibles utilisent désormais « projet CapCut ».
- Le modèle technique conserve `draftId` et `capcutDraftId`, car ils identifient la ressource CapCut locale sans modifier le contrat serveur.

#### Prévention

- Réserver « brouillon local » aux explications techniques éventuelles ; ne pas l’utiliser comme libellé principal de navigation ou d’action.

#### Validation

- `pnpm typecheck`, lint ciblé, build de production et les 4 tests du contrat `speech-automation-contract` réussis.

### Limites / risques

- Le parcours navigateur complet reste à rejouer dès que le fournisseur d’authentification local expose sa route de connexion. Les tests automatisés utilisent des fixtures/copies et ne modifient pas un brouillon CapCut de production.

## Limites / risques

- Le nettoyage radical ne permet pas de restaurer les dix espaces speech supprimés ; seule la sauvegarde CapCut historique existante est conservée.
- L’ouverture et l’écriture restent soumises à CapCut fermé, aux miroirs de timeline et à la disponibilité locale de FFmpeg/Whisper/détection humaine.
- La détection des brouillons dépend toujours des dossiers et métadonnées CapCut présents sur cet ordinateur.
