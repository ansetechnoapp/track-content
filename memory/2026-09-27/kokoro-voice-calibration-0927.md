# Voix off Kokoro du projet `0927` : calibration mesurée, auditions exposées, corpus incohérent

Date : 2026-09-27. Dossier concerné : `project/00000006`, brouillon CapCut `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A`, projet Studio `projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d`.

## Faits observés

- Décisions de l’utilisateur recueillies cette session : garder le **16:9**, type **Réaction documentée**, **19 min 16 s sans coupe**, visuels en **16 fonds + 6 plans héros**, voix **Kokoro locale**, voie des images = **plaques procédurales locales**, et **la voix avant tout rendu visuel**.
- `voice:polish` (`tools/voice-polish.mjs`, lu intégralement) **ne génère aucune voix** : il nettoie un audio existant avec FFmpeg (`--voice-source`, `--voice-pace`, `--hum`, `--declip`). La note de la session précédente qui présentait `voice:polish` comme « Kokoro local » était donc fausse.
- La génération Kokoro existait déjà sans être déclarée : `tools/generate-kokoro-fr.py` (Kokoro-82M via `kokoro-onnx` 0.6.1, `EspeakG2P("fr-fr")`, découpe par phrases ≤ 260 car, plage de vitesse verrouillée 0,75 à 1,20, WAV PCM 16 sous-typé). Poids réellement présents : `models/kokoro/kokoro-v1.0.onnx` (325 532 387 o) et `models/kokoro/voices-v1.0.bin` (28 214 398 o), interpréteur `.venv-kokoro\Scripts\python.exe`.
- Débit imposé par la piste de textes, mesuré dans `draft_content.json` : 21 442 caractères prononçables sur 1 052,6 s de somme de durées de segments (emprise 1 155,4 s), soit **20,37 car/s** ; par fenêtre de 60 s entre 17,2 et 22,8 ; médiane par segment 21,8 ; maximum 72 ; 71 segments sous 0,8 s ; 102,8 s de temps libre seulement sur 608 jointures.
- Débit mesuré de Kokoro `ff_siwis` : 1 370 caractères en **78,157 s** à vitesse 1,0 avec pauses 0,18 s, soit 17,53 car/s. Écart brut ≈ +15 % de durée à rattraper.
- Structure réelle du brouillon relue : 3 pistes (`video` 0 segment, `text` 609, `text` 609), matériaux dans `materials.texts`, texte lu dans `recognize_text` (le champ `text` **n’existe pas**), timing dans `timeline_timerange`/`target_timerange` en microsecondes.
- Le corpus est une transcription automatique imparfaite : 368 segments sur 609 sans ponctuation finale, 21 jointures qui cassent l’élision (`n 'a`, `c 'est`, `d 'avoir`), et des noms incohérents pour une même entité (`Anthropx` ×3, `Anthropique` ×6, `Entropique` ×5), plus `bord en avant` pour « bond en avant » et `infothèques`.
- `tools/capcut-voice-sync-service.mjs` (seule écriture audio testée du dépôt, exposée en API `POST /api/capcut/control/projects/{draftId}/voice-sync/{preflight,apply}`) **clone le brouillon** (`cloneSpeechCapcutProject`, `safeCopy: true`, `protectedSourceDraftId`) et **ajoute sa propre piste de textes** « VOIX OFF · MOTS SYNCHRONISÉS · BAS SÉCURISÉ » : inadapté tel quel, il dupliquerait les 609 sous-titres et n’écrirait pas dans le projet lié. `capcut-overlay-insert` n’insère que de la vidéo.
- Le TTS intégré au serveur de parole est `engine: "edge-tts"` (voix Microsoft en ligne `fr-FR-RemyMultilingualNeural`, `VivienneMultilingualNeural` ; `fr-FR-DeniseNeural` bannie par `memory/2026-09-09/voice-edge-tts-rejected.md`), plafonné à `MAX_TTS_CHARACTERS = 20000` — le corpus en compte 21 442, donc refusé en un seul job.
- Centre de résultats (`app/components/tools-result-center.tsx`) : aperçus limités à l’image, la vidéo et le texte, **aucun lecteur audio** ; le domaine `ToolArtifactKind` déclarait pourtant déjà le type audio.
- Le service de rendu vidéo (8788) n’était plus à l’écoute alors que l’orchestrateur l’avait annoncé « déjà disponible » au démarrage : le `GET /api/tools/artifacts` proxifié renvoyait 503 « registre local indisponible » tandis que 8789 (parole) répondait.

## Cause confirmée

- Confondre `voice:polish` (post-traitement) et la génération TTS : deux étapes distinctes, aucun lien d’appel entre elles. La règle « relire le script avant d’annoncer ce qu’il fait » s’applique aussi aux outils du dépôt, pas seulement aux consignes.
- Les sous-titres ont été calés sur le débit d’un locuteur humain rapide (≈ 20 car/s). Tout TTS réglé sur sa vitesse naturelle dérive d’environ 15 %, soit ~2,5 minutes sur 19 minutes, et le découpage en 609 fragments n’est pas un script : regrouper par phrase et rétablir les élisions est un prérequis de qualité, pas un raffinement.
- L’incohérence des noms propres vient de la reconnaissance automatique du brouillon source, pas d’une décision éditoriale ; la corriger pour la voix sans la corriger à l’écran ferait diverger l’audio et les sous-titres.
- Le 503 du centre de résultats venait de l’absence du processus 8788, pas d’un défaut du proxy ni d’une restriction réseau de workerd : l’orchestrateur ne fait qu’un test TCP au démarrage et ne surveille pas la mort ultérieure d’un service « déjà disponible ».

## Résolution appliquée

- Calibrage mesuré, pas supposé : **`--speed 1.15 --pause 0.12`**. Contrôlé sur deux fenêtres réelles — ouverture 0,53 → 69,33 s rendue en 70,459 s (+2,4 %) ; passage chiffré 602,0 → 662,9 s rendu en 60,661 s (−0,4 %).
- Aucune narration complète lancée : la règle de validité auditive est antérieure et reste active. Deux auditions seulement, choisies pour couvrir deux registres différents (accroche orale et passage saturé de chiffres).
- Fichiers déposés sous `public/production/0927-auditions-voix/` et **enregistrés dans le centre de résultats** du projet (`POST /api/tools/artifacts`, outil `voice`, type `audio`, artefacts `0927-audition-voix-a-ouverture` et `0927-audition-voix-b-donnees`, HTTP 201 ; relecture par `GET /api/tools/artifacts` via l’app : 200, 2 artefacts).
- Lacune d’interface comblée plutôt que contournée : branche audio ajoutée à `previewData` (`data:audio/…` et `data.audioUrl`) et lecteur `<audio controls>` avec `<track>` dans `tools-result-center.tsx`, classe `.tools-result-audio` dans `globals.css` — le téléchargement restait possible, l’écoute ne l’était pas.
- Script Kokoro **déclaré comme outil réutilisable** conformément à `AGENTS.md` : entrée `audio.kokoro-fr` dans `tools/agent-script-registry.mjs` (family « Production vidéo », risk « render », exécutable résolu depuis `.venv-kokoro`, 5 entrées dont vitesse et pause), commande `voice:kokoro-fr` dans `package.json`, et nouvelle section « Poser une voix off française générée localement (Kokoro) » dans `tools/video-production/README.md` avec les quatre pièges documentés (calibrage, élisions, erreurs de transcription, audition obligatoire) et la distinction `voice:polish` / génération.
- Faits consignés dans le dossier : `plan.md` (section « Voix off — calibration mesurée et points à trancher », correction du tableau des chaînes et de la ligne de décision « Voix », voie d’insertion audio marquée non résolue), `Info.md` (outil de génération corrigé, catégorie alignée), `users.md` (décisions de l’utilisateur, deux décisions attendues de lui).
- Service 8788 relancé (`node tools/video-render-server.mjs`) puis vérification bout en bout depuis l’app : `/tools` 200, `/production/0927-auditions-voix/audition-a-ouverture-1p15.wav` 200 (3 382 060 o), artefacts listés 200.

## Prévention

- **Ne jamais attribuer une capacité à un outil sans avoir lu son CLI.** `voice-polish.mjs` s’annonce lui-même : « Traite une voix déjà générée ou enregistrée ». Vérifier aussi l’inverse : un script présent et fonctionnel (`generate-kokoro-fr.py`) peut n’être déclaré nulle part et rester invisible des agents.
- **Mesurer le débit de la piste de textes avant de choisir une vitesse TTS** : `caractères ÷ somme des durées des segments`, par fenêtre, avec médiane et maximum. Un texte de légende impose son débit ; un TTS à vitesse naturelle dérive de 10 à 20 % et ne se rattrape pas après coup.
- **Un texte de légende automatique n’est pas un script** : regrouper par phrase (368/609 segments sans ponctuation finale) et recoller les élisions cassées aux jointures (21 ici) avant toute synthèse, sinon la voix bute à chaque apostrophe.
- **Toute erreur de transcription visible à l’écran doit être tranchée avant la voix** : corriger l’audio sans corriger les sous-titres crée une divergence l’audio/image, et l’agent ne décide pas seul du nom propre d’autrui.
- **Le centre de résultats doit pouvoir écouter ce qu’il livre** : un artefact `kind: "audio"` sans lecteur ne valide pas une voix ; dorénavant la branche existe, l’utiliser plutôt que d’envoyer l’utilisateur dans un dossier local.
- **Après un démarrage de pile locale, contrôler chaque service par requête HTTP réelle**, pas au seul test TCP : `dev-local.mjs` déclare « déjà disponible » un port qui écoute encore et ne voit pas un service mourir ensuite. Symptôme : 503 « registre local indisponible » sur les routes proxifiées alors que l’application tourne.
- Relire la langue de ses propres fichiers générés avant livraison : cette session a encore produit un idéogramme intrus (« 写入 »), « Sorte des erreurs » et « Retention de l’utilisateur », corrigés après coup.

## Validation réalisée

- `pnpm exec tsc --noEmit` : `TSC_EXIT=0`. `pnpm exec eslint` sur `tools/agent-script-registry.mjs` et `app/components/tools-result-center.tsx` : `LINT_EXIT=0` (après correction d’une erreur `jsx-a11y/media-has-caption` sur le `<audio>` ajouté).
- `node --test tests/tools-cockpit-contract.test.mjs` : 6/6. `node --test tests/agent-script-*.test.mjs` : 3/3.
- Registre : `bun tools/project-dossier-manager.mjs index` puis `audit` → `errors: []`, 6 dossiers ↔ 6 projets Studio, 24 brouillons CapCut, prochain identifiant `00000007` (contrôle du 2026-09-27 à 17:58:56Z), preuve que les lignes éditées d’`Info.md` ne cassent ni la vue ni les gardes.
- `node tools/agent-script-manager.mjs show audio.kokoro-fr` et `plan audio.kokoro-fr` résolvent l’entrée déclarée.
- Aucun fichier CapCut modifié : ni piste audio insérée, ni timeline écrite, ni miroir touché. Le brouillon `0927` reste à 0 média, 609 + 609 textes. La voie d’insertion audio est explicitement ouverte.
- Aucune dépense, aucune carte bancaire, aucun service payant : Kokoro tourne sur la machine ; le générateur d’images de l’agent reste refusé et n’a pas été relancé.
