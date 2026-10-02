# Voix dans Track Content Desktop — 1 octobre 2026

## Faits observés

- Le registre natif exposait déjà le nettoyage audio local par `audio.voice-polish`, avec origine, cadence, ronflette et rapport; le réglage `--declip` du CLI n’était pas représenté dans les entrées du registre ni dans son formulaire egui générique.
- Le CLI convertissait `--declip` par `Boolean(value)`. Cela fonctionne pour un drapeau nu ou une valeur `on`, mais une valeur déclarative `off` serait aussi truthy en JavaScript.
- Le refus de remplacer une sortie existante sans `--force` était déjà assuré par `Boolean(args.force)` transmis au domaine (valeur false lorsque l’option est absente) et documenté dans le guide.

## Cause confirmée

Le catalogue et le runner du nettoyage étaient présents, mais le registre ne reflétait pas tous les paramètres du CLI. Exposer `off/on` sans normaliser les chaînes aurait inversé la valeur désactivée.

## Résolution appliquée

- Ajout de l’entrée `declip` en choix fermé `off/on` au registre de scripts, transmise avec `--declip`.
- Normalisation explicite des options `--declip` et `--force`; `declip` absent ou `off` reste désactivé, `on` l’active, et remplacer une sortie demande toujours `--force`.
- Mise à jour du statut et de l’inventaire de parité Voix; génération TTS, écoute/édition native et synchronisation CapCut restent à réaliser.

## Prévention

- Toute option à choix binaire venant d’une interface doit être convertie en booléen par une table de valeurs explicite, jamais par vérité JavaScript d’une chaîne.
- Conserver la sortie audio en mode non-remplacement par défaut; le formulaire natif n’offre pas de commutateur `--force`.

## Validation réalisée

- `pnpm exec node --test tests/voice-polish.test.mjs tests/native-script-bridge.test.mjs` : 8/8 réussis, dont le traitement local FFmpeg, le déclipping activé depuis la valeur `on`, le refus de remplacer une sortie présente et le plan CLI du registre.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 38/38 réussis.
- `git diff --check` : réussi; avertissements Git limités à la conversion CRLF de fichiers déjà modifiés.
- Aucun rendu de production ni accès à CapCut n’a été lancé.

## Extension TTS Edge — 1 octobre 2026

### Faits observés

- Le catalogue natif proposait déjà des auditions et le nettoyage vocal, mais n’avait pas de génération Edge TTS dans le module Desktop.
- Le dépôt contient `edge-tts-word-sync.py`, qui applique au plus une nouvelle tentative réseau avant tout octet audio et ne bascule pas vers Kokoro.
- La dépendance Python `edge-tts` est disponible localement; seule l’aide CLI a été consultée avant d’ajouter le contrôle de catalogue. Aucune narration de projet n’a été envoyée ni générée.

### Cause confirmée

L’écran natif ne disposait ni d’un formulaire pour préparer les paramètres Edge TTS, ni d’un adaptateur fermé qui lie une demande vocale au projet Desktop, au bail partagé et aux artefacts contrôlés.

### Résolution appliquée

- Ajout d’un catalogue partagé de voix/profils Edge TTS et d’un runner `tools/native-tts-runner.mjs` à deux actions allowlistées : précontrôle et génération.
- Le précontrôle interroge le catalogue de voix Edge sans envoyer le texte, vérifie paquet, FFmpeg, bail `speech-inference`, verrou `voice-tts`, espace disponible et destination Desktop.
- Le formulaire egui prépare une audition de 1 500 caractères maximum avec une ouverture et un paragraphe chiffré; après ouverture du MP3 et confirmation explicite de l’écoute, la narration complète est permise seulement pour le même projet, la même voix, la même langue, le même profil et les mêmes réglages.
- La validation d’audition référence son `request_id`; chaque action verrouille le chemin de demande et son SHA-256. Le runner refuse un fichier modifié depuis l’approbation; `audio.tts-generate` est `desktopApprovalOnly` et le CLI `voice:tts` ne fait qu’afficher son plan.
- Le runner produit MP3, SRT, rapport et reçus SHA-256; le pont vérifie projet, but, demande, empreinte, chemin, taille et contenus, puis enregistre opération et artefacts de façon atomique dans SQLite.
- Le précontrôle Edge seul peut être lancé depuis le CLI natif en lecture seule; il interroge le catalogue de voix sans envoyer le texte. La génération reste dans l’application native.

### Prévention

- Ne jamais envoyer le texte au catalogue Edge durant un précontrôle; aucune bascule automatique Kokoro.
- Toujours utiliser le bail et le verrou partagés. Ne pas enregistrer un reçu tant que projet, but, requête et fichiers ne correspondent pas aux empreintes.
- Ne pas autoriser de narration complète sans audition écoutée et validée; révoquer la validation dès que la voix, la langue, le profil ou un réglage change.
- L’approbation Desktop doit couvrir l’empreinte du fichier, pas seulement son chemin.
- La validation du runner ne prouve pas la disponibilité du service au moment d’une génération réelle.

### Validation réalisée

- `node --test tests/native-tts-runner.test.mjs tests/voice-polish.test.mjs tests/agent-script-manager-contract.test.mjs` : 17/17, dont audition courte, référence d’audition obligatoire, exécution interdite au CLI et traitement local FFmpeg.
- `node --check tools/native-tts-runner.mjs tools/tts-voice-catalog.mjs` : réussi; `pnpm run scripts:doctor` : 53 scripts agents, 5 raccourcis, 56 commandes pnpm valides.
- `pnpm run voice:tts -- --input requestPath=... --input requestSha256=...` affiche le plan fermé et n’exécute pas la génération.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 48/48.
- `git diff --check` : réussi, avec avertissements Git de normalisation LF/CRLF dans le dépôt.
- Aucun appel au catalogue Edge en ligne, aucune génération audio réelle, aucun essai d’écoute ni écriture CapCut réalisés.

## Synchronisation mot à mot vers le brouillon CapCut lié — 1 octobre 2026

### Faits observés

- Le module Voix natif produisait et enregistrait déjà une narration Edge TTS, son MP3/SRT/rapport et des repères mot à mot, mais ne synchronisait pas ces résultats au brouillon lié.
- La fiche projet Desktop conserve `projectId`, `draftId`, les deux titres et une révision courante; les sorties TTS ont un `requestId` et des empreintes enregistrés.

### Cause confirmée

Il manquait un contrat reliant sans ambiguïté la narration courante, la révision Desktop et l’unique brouillon CapCut avant toute écriture, ainsi qu’une action native approuvée qui sauvegarde et audite les miroirs du brouillon. Le smoke test a d’abord été bloqué avant installation : PowerShell interprétait l’apostrophe typographique d’un message entre quotes comme son délimiteur de fin.

### Résolution appliquée

- Ajout du schéma fermé v1 et du service `capcut-voice-sync-native-service.mjs`, avec précontrôle en lecture seule et application sous bail partagé `capcut-write`.
- Le service vérifie l’association unique, les titres exacts, la révision, le `requestId` commun MP3/rapport, les SHA-256, CapCut fermé et les miroirs; il refuse une destination de résultat préexistante au lieu de l’écraser.
- L’écriture append-only ajoute une piste WAV et une piste de textes mot à mot au brouillon lié; elle sauvegarde les fichiers concernés, audite le résultat et restaure les miroirs si une erreur synchrone survient. Le rapport et l’opération sont inscrits dans SQLite par la GUI après validation du reçu.
- Les commandes `audio.capcut-sync-preflight/apply` sont allowlistées; l’application reste réservée à la confirmation Desktop. Le module prépare la demande depuis les artefacts de la narration active et demande un précontrôle avant de révéler l’action d’écriture.

### Prévention

- Exiger le lien exact `projectId`/`draftId`, des titres strictement égaux et la révision courante juste avant l’écriture; une sélection de brouillon ne crée jamais à elle seule un lien.
- Ne modifier aucune piste existante; sauvegarder les miroirs avant les écritures et vérifier la restauration après erreur.
- Garder l’opération d’application derrière l’approbation Desktop et le verrou partagé `capcut-write`; ne jamais lancer le service sur un brouillon utilisateur pour vérifier son fonctionnement.
- Analyser les scripts PowerShell de packaging avant exécution et éviter les apostrophes typographiques dans les chaînes à apostrophes ASCII.

### Validation réalisée

- `pnpm exec node --check` sur le service et son test : réussi.
- `pnpm exec node --test --test-concurrency=1 tests/capcut-voice-sync-native-service.test.mjs tests/capcut-voice-sync-audit.test.mjs tests/agent-script-manager-contract.test.mjs` : 25/25 réussis, avec base SQLite et brouillon CapCut synthétiques, refus de révision périmée, ajout/audit/idempotence, restauration après panne simulée et restauration lors d’une annulation après l’écriture de la timeline.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 96 réussis, 0 échec, 1 test ignoré.
- `pnpm run scripts:doctor` : 79 scripts agents, 5 raccourcis et 61 commandes pnpm valides; `git diff --check` réussi (avertissements de normalisation de fins de ligne seulement).
- `pnpm run voice:capcut-sync -- plan audio.capcut-sync-preflight ...` : plan fermé affiché; aucune action de précontrôle ou écriture exécutée par la commande de validation.
- `cargo fmt --check` non disponible : composant `rustfmt` absent de la toolchain installée. Le test Cargo a compilé et validé le code natif.
- Après correction du message PowerShell en chaîne à guillemets doubles, l’analyseur `Parser::ParseFile` passe; le smoke test r8 se termine avec le profil temporaire désinstallé et ses données conservées.
- `7z.exe t -mmt=4 native/track-content-desktop/dist-native-20261001-r8/TrackContentDesktop-0.1.0.zip` : `Everything is Ok`, 4 295 dossiers et 47 587 fichiers (650 Mio compressés).

### Limites / risques

- Aucun brouillon CapCut utilisateur n’a été ouvert ni modifié; la validation reste sur une copie synthétique, et le comportement réel sous une version installée de CapCut et Windows n’est pas encore vérifié.
- Aucun appel au service Edge TTS, aucune génération, écoute ou inspection visuelle du GUI n’a été réalisé dans cette tranche.
- Le paquet r8 inclut et vérifie par empreinte le service et le schéma; son smoke confirme les deux commandes allowlistées dans la CLI installée. Le traitement audio et l’écriture CapCut restent validés seulement avec fixtures synthétiques, pas sur un brouillon utilisateur.
