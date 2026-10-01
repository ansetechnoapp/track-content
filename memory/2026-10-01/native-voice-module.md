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
