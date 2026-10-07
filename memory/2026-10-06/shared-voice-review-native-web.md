# Validation vocale partagée entre Web et Desktop natif

## Faits observés

- L’utilisateur a demandé de pouvoir écouter et valider depuis l’interface native ou `/tools`, avec synchronisation dans les deux sens.
- `/tools` exposait déjà **À écouter et valider**. Le Web crée un artefact `voice-review-decision` dans le registre local `tools/artifacts`; `audio.voice-review-status` et `audio.voice-narration-review-status` relisent ce même registre.
- Le module natif Voix gérait ses approbations locales de pré-audition dans son parcours TTS, mais n’affichait ni les artefacts de revue Web ni le même panneau de décision. Cette approbation native locale n’était pas l’autorité de la revue Web.
- Après mise en place de la synchronisation, `voice-narration-review-status` a relu pour le projet `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952` l’artefact `voice-narration-9138c78a-6fe7-451a-bc3b-ca8c5c287c0f` comme déjà `approved`, par la décision `voice-review-0d6d70a7-6165-4087-82d2-22aae9892631`. Durée 25,97 s; couverture de minutage `complete`. Aucune piste CapCut n’a été modifiée.

## Cause confirmée

Les deux expériences avaient des autorités différentes : le Web publiait des événements dans son registre partagé, alors que les décisions du flux TTS local natif alimentaient uniquement l’état natif. Le Desktop ne pouvait donc ni afficher les résultats en attente du Web, ni refléter les choix déjà faits dans le Web.

## Résolution appliquée

- Ajout de `native/track-content-desktop/src/voice_review.rs`. Le Desktop vérifie `/api/desktop/session`, récupère le `owner_key` confirmé, puis lit les artefacts exacts du projet dans l’API partagée `8788`.
- Ajout de **Voix → À écouter et valider** dans la GUI native. Le panneau montre les auditions et narrations en attente, inclut un lecteur audio natif intégré, permet **Valider ce choix** ou **Écarter ce choix**, et affiche les décisions déjà synchronisées.
- L’écoute native télécharge uniquement un `audioUrl` sous `/production/`, dans une limite de 48 Mio, sans redirection. Si une empreinte `audioSha256` est présente, elle doit correspondre avant l’écoute.
- Les deux interfaces interrogent le même registre à intervalle de 2,5 secondes. La GUI native écrit les mêmes champs `voice-review-decision` que le panneau Web : groupe, choix et liste exacte d’identifiants d’artefacts.
- Le service d’artefacts sérialise les décisions d’un groupe, vérifie que la décision correspond à tous les audios de l’option, rend la répétition exacte idempotente et refuse une décision concurrente conflictuelle en HTTP 409.
- Mise à jour de `AGENTS.md`, `project/AGENTS.md` et du README natif pour interdire les décisions parallèles en SQLite et documenter les deux points de validation.

## Prévention à conserver

- Une demande de validation vocale n’a qu’un journal partagé; ne pas recopier son état dans SQLite native.
- Après un clic dans l’une ou l’autre interface, relire le statut avec le script de revue autorisé avant toute opération dépendante.
- Si l’identité du projet, du groupe, du choix ou des artefacts a changé, refuser l’écriture et actualiser la liste.

## Validation réalisée

- `node --test tests/tool-artifact-catalog.test.mjs`: 4 réussis, dont la course entre deux approbations, la vérification de l’ensemble exact d’audios et la répétition idempotente.
- `cargo test --locked --jobs 2 voice_review::tests -- --nocapture`: 2 réussis; couvre la lecture d’un choix approuvé partagé et le blocage d’un artefact d’approbation incohérent.
- `cargo check --locked --jobs 2`, `cargo build --locked --jobs 2` et `pnpm typecheck` réussis. Le binaire de développement a été reconstruit.
- `pnpm run project:registry-audit`: 7 dossiers, 7 entrées Index, 7 Desktop, 7 SQLite et 7 Studio/D1; état synchronisé.
- Statut réel de la narration du projet 00000002 relu après l’implémentation : `approved`, `continue_allowed: true`, 25,97 s, minutage complet.
- Le binaire de développement a été reconstruit puis lancé; Windows rapporte le processus `track-content-desktop` avec le titre de fenêtre « Track Content Desktop ». Le panneau lui-même n’a pas été observé visuellement.
