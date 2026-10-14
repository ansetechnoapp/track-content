# Dépôt agent dans le Studio ouvert — 13 octobre 2026

## Demande et résultat réel

L’utilisateur demande que les agents remettent les travaux dans le Studio pour sa revue et emploient le navigateur du logiciel. La règle permanente appartient au [fichier 07](../agents/07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé). Les anciens passages normatifs des fichiers 03 et 10 autorisant le navigateur Codex ont été remplacés par ses pointeurs; les comptes rendus historiques sont conservés.

Projet réel : `00000009`, **Une minute pour commencer**, `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId` `94D1C057-99FA-46FE-BF50-E5D052FBC705`.

- Cinq PNG v3 de 1080 × 1920, calculés à 2, 16, 29, 41 et 52 s dans une iframe temporaire de la WebView2 intégrée, puis examinés. Chaque scène possède son intention, ses choix visuels et son mouvement dans le Studio.
- Trois prises filmées indexées : 285, 965 et 847 images à 25 i/s, durées 11,4 s, 38,6 s et 33,88 s.
- Masters v1/v2 importés comme deux versions d’un rendu : 1 800 images et 60 s chacun. Le lecteur intégré a chargé la v2 avec `readyState:4`, 1080 × 1920, durée 60 s, sans erreur vidéo.
- Captures réelles de la planche, de la frame et de la bibliothèque à quatre rendus. Le panneau de frame propose Corriger, Refaire et Remarque. Message agent durable déposé sans quitter le Studio : demande `36eac3ff-537c-4151-be0d-ba330de882ff`.

Les [preuves live](../../project/00000009/production/revision-v3/review/studio-live-verification.json), [captures](../../project/00000009/production/revision-v3/review/studio-board-live.png), [manifeste](../../project/00000009/production/revision-v3/studio-review.json) et [reçu](../../project/00000009/production/revision-v3/studio-review.json.studio-receipt.json) fixent l’état exact. Planche finale : révision **7**, `canApprove:true`, `approvalCurrent:false`. Aucun master v3 n’est encore encodé; la décision de planche reste humaine. CapCut n’a pas été modifié.

## Causes et corrections

1. **Projet absent du catalogue métier importé** : `select_project` utilise maintenant le registre canonique actif. `studio_reveal` conserve les commentaires, sélectionne le contexte exact et recharge la vue. `state.studio` permet de vérifier le projet, la vue et les révisions affichées.
2. **Faux négatif CDP** : la sonde TCP attendait une fin de connexion HTTP malgré une WebView2 vivante. Une requête HTTP bornée vérifie `/json/version`, le port et le nonce exact de `DevToolsActivePort`. Le lecteur réel est ensuite annoncé `available` et interrogé par CDP.
3. **Première ligne FFprobe CSV** : du side data SEI suivait le PTS zéro (`0,H.26[45] User Data…`). L’appel supprime les champs de side data et le parseur lit le premier champ numérique, y compris `0,`. Les cinq MP4 ont ensuite été importés et indexés réellement.
4. **Budget de dépôt insuffisant** : le script réserve maintenant les 1536 Mio, deux threads et le verrou `native:editing-studio-media` exigés par le worker, avec le verrou de projet du gestionnaire.
5. **Préparation déléguée à l’utilisateur** : préparation PNG et dépôt sont autorisés par conversation dans le registre pour la demande de production; la validation de planche reste humaine.
6. **Calcul navigateur** : le runner Canvas attache une WebView2 du logiciel, vérifie H.264/WebCodecs et retire seulement son iframe. La build CEF actuelle ne déclare pas H.264. Les attentes `requestAnimationFrame` ont été retirées des opérations hors écran où elles pouvaient suspendre l’export PNG.

## Reprise et mesures

`video.studio-review-publish` est générique, piloté par manifeste et enregistré dans le registre et `package.json`. Il utilise les commandes métier, fige les requêtes et conserve leur idempotence. Il vérifie `Info.md`, le projet exact, les chemins confinés et les hashes. Les scènes identiques sont conservées; les vidéos déjà publiées sont réutilisées après hash du fichier stocké. Les hashes MP4 sont calculés en flux.

- Rejeu `agent-run-08143f6a-096a-49b5-93cc-22c1e6b21b5b` : 22:16:08.387 → 22:16:14.256 UTC, **5,869 s**; révision 6 et identifiants conservés, révélation `completed`.
- Correction de description `agent-run-a2c4f78e-17da-46ce-ba3a-48298be99967` : 22:25:45.254 → 22:25:54.003 UTC, **8,749 s**. Seule la cinquième frame reçoit une deuxième révision; les quatre autres gardent une révision et les cinq versions vidéo gardent leurs identifiants. Planche 7. Ces opérations différentes ne constituent pas un benchmark de gain de vitesse.

La fenêtre a été fermée normalement une fois pour charger le nouveau code, puis laissée ouverte sur le Studio. Build SHA-256 `72c741bba29c7cc1ae695ac8f05780360b2ee203f3f442e6eacf20d61372cebf`, compilée sous scheduler depuis le même arbre source. L’activation au chemin debug habituel a réussi pendant l’ouverture de la version préparée. Session finale `ac859277-bedf-4112-b058-bcedf995452f`, PID 35960.

## Validation et limites

Compilation native, contrôles de syntaxe Node ciblés et `git diff --check` réussis. Le parseur initial avait passé six tests ciblés. Aucun test de suite natif complet n’a été lancé pour ce lot. Les contrôles live décrits portent sur les médias et le profil réels.

Le canal permet aux agents du même profil de publier, révéler, lire les événements et recevoir les retours; il ne démarre pas automatiquement un modèle LLM. Les lecteurs et la revue sont opérationnels. Les commandes de montage multipiste, d’import manuel et d’export de timeline de l’interface restent désactivées. Le MP4 v3, ses transitions complètes et son écoute finale ne sont pas validés par cinq PNG.
