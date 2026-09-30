# Production vidéo réutilisable par les agents

Ce guide accélère l’assemblage de clips locaux dans CapCut. Les animations, captures, séquences générées, vidéos déjà disponibles et narrations restent des choix propres à chaque projet; le manifeste et l’export CapCut sont communs. Le préflight vérifie Node, Python, FFmpeg, FFprobe, OTIO et les adaptateurs CapCut; aucun autre éditeur n’est requis.

Le catalogue global, les raccourcis et les règles d’ajout de commandes se trouvent dans [`scripts/README.md`](../../scripts/README.md). Après lecture des consignes, lancer `pnpm run scripts:preflight` pour auditer les liaisons Studio / CapCut et vérifier les outils vidéo avant la préparation.

## Parcours rapide

1. Lire `AGENTS.md`, `project/AGENTS.md`, `project/Index.md`, `memory/index.md` et la mémoire vidéo correspondante.
2. Préparer les MP4 dans le dossier du projet, par exemple `project/00000008/production/capcut-media/`. Le manifesteur trie les noms naturellement (`scene-2.mp4` avant `scene-10.mp4`). Garder les clips verticaux 1080 × 1920, 30 i/s.
3. Générer le manifeste depuis l’identité déjà vérifiée dans `Info.md` :

   ```powershell
   pnpm run video:capcut-manifest -- --project 00000008 --media-dir production/capcut-media --track-name "Track Content · Sujet · Montage"
   ```

   `--project` est l’identifiant local du dossier. Le dossier média est relatif à ce projet. Le script mesure chaque flux vidéo avec `ffprobe` et crée `project/00000008/production/capcut-manifest.json`. Pour raccourcir volontairement un clip, diminue `durationSeconds` en conservant `sourceDurationSeconds`; le segment sera coupé à cette durée depuis son début. Ajoute `--dry-run` pour prévisualiser les valeurs sans écrire. Si le manifeste existe déjà, l’outil s’arrête; après contrôle, `--replace` permet explicitement de le régénérer.

4. Fermer CapCut puis lancer l’assemblage protégé :

   ```powershell
   pnpm run capcut:production-export -- --project-id 00000008 --input manifestPath=project/00000008/production/capcut-manifest.json
   ```

5. Lire le rapport JSON de sortie, puis ouvrir le brouillon CapCut du projet et relire la nouvelle piste avant l’export final natif.

## Contrôles pris en charge

- Titre exact, `projectId` et `draftId` tirés de `Info.md` et comparés au brouillon CapCut sélectionné.
- De 1 à 100 MP4, ordre de scène et durées variables; le total doit correspondre au manifeste.
- Résolution, cadence, durée et présence audio vérifiées sur les fichiers réels avec `ffprobe`.
- CapCut fermé, schéma 360000 pris en charge, canevas vertical 9:16 correspondant, piste au nom unique.
- Copie dans le dossier média interne du brouillon, une seule nouvelle piste ajoutée après la fin de la timeline existante, contrôle des miroirs, snapshots et restauration en cas d’échec.

## Prévisualiser et appliquer une opération de timeline CapCut

Ces raccourcis passent par le gestionnaire et son ordonnanceur. Indiquer le projet CapCut explicitement; commencer par l’inspection et les prévisualisations, qui n’écrivent rien :

```powershell
pnpm run capcut:inspect -- --project-id 00000007 --input "projectPath=C:\\...\\draft_content.json"
pnpm run capcut:split -- --project-id 00000007 --input "projectPath=C:\\...\\draft_content.json" --input cutPositions=3.2,6.5 --input trackIndex=0
```

`capcut:split` est toujours une simulation. Pour écrire après examen du plan, utiliser `capcut:split-apply` avec les mêmes entrées. Elle exige CapCut fermé, revalide juste avant l’écriture et crée une sauvegarde complète. Fournir l’index de la piste vidéo inspectée, sans sélectionner implicitement toutes les pistes.

Pour simuler le retrait de plages et vérifier que le brouillon ne contient pas de pistes audio, texte ou effet susceptibles de se désynchroniser :

```powershell
pnpm run capcut:remove -- --project-id 00000007 --input "projectPath=C:\\...\\draft_content.json" --input "segments=00:00:02.000-00:00:04.000"
```

`capcut:remove` est en lecture seule. Pour appliquer le retrait, utiliser `capcut:remove-apply` avec les mêmes entrées; cette tâche exige CapCut fermé, relance les contrôles, refuse les pistes non vidéo et crée une sauvegarde avant d’écrire. Le chemin cible doit toujours provenir du projet CapCut explicitement sélectionné.

## Classer un projet par son type de contenu

Le type de contenu (`Tutoriel`, `Transformation avant / après`, …) est une **vue** du registre, pas un rang de dossier : les dossiers-projets restent des identifiants numériques à la racine de `project/`. L’autorité est le champ `Type de contenu` du projet Studio; `Info.md` et `project/Index.md` (colonne « Type de contenu » et section « Répertoire par type ») n’en sont que des reflets.

```powershell
pnpm run project:type-reconcile -- preview --folder 00000003
pnpm run project:type-reconcile -- apply --folder 00000003 --type "Transformation avant / après" --from "Type de contenu" --subject-to "Sujet confirmé"
pnpm run project:dossiers -- index
pnpm run project:dossiers -- audit
```

`index` régénère `project/Index.md` (colonnes, « Répertoire par type », mesures, compteurs) à partir des `Info.md` et de l’inventaire local : ces zones ne se tiennent jamais à la main. Depuis le 27 septembre 2026, l’audit refuse une vue restée obsolète après un changement de type, ce qui rend l’étape `index` obligatoire avant `audit`.

`--from` indique le libellé réellement présent dans `Info.md` quand il diffère du libellé canonique (`Type confirmé`, `Type de contenu / sujet`, …); `--subject-to` reçoit la description libre existante, qui n’est jamais supprimée. Le type doit être canonique ou déjà être la valeur confirmée du projet Studio (un type personnalisé se déclare d’abord dans l’interface Studio, Bibliothèque · Types, qui le stocke dans le navigateur). L’audit refuse désormais un `Info.md` dont le type diffère de celui de Studio.

Le workflow actuel vise les clips 1080 × 1920 à 30 i/s. Les scènes visuelles et les outils employés pour les produire restent adaptables au sujet; cette chaîne n’impose pas de générer toute la vidéo avec un modèle.

## Produire la formation Codex sans recalculer chaque scène

`pnpm run video:codex-training` produit les huit scènes et leur narration locale. Remotion rend une seule composition de 60 secondes en 540p; FFmpeg fabrique l’aperçu 1080p puis extrait chaque plage horodatée de ce rendu pour produire les clips 1080 × 1920. Cela évite de relancer Chromium/Remotion huit fois pour recalculer des images déjà présentes dans l’aperçu. Chaque MP4 et sa durée restent contrôlés avant l’écriture du manifeste CapCut. Les intermédiaires de scènes séparés en 540p ne sont plus régénérés.

## Politique de moteur vocal et option Kokoro sur demande

Edge TTS est le moteur par défaut pour les auditions et les narrations générées. En cas d’erreur de connexion, son script effectue au plus une nouvelle tentative avant le début de l’audio. Si Edge reste indisponible, arrêter et signaler l’erreur; ne pas changer de moteur automatiquement. Kokoro reste une option locale séparée : l’utiliser seulement à la demande explicite de l’utilisateur ou après avoir obtenu son autorisation explicite. Une erreur Edge ne vaut jamais autorisation.

## Poser une voix off française générée localement (Kokoro — demande explicite requise)

`voice:polish` (**`tools/voice-polish.mjs`**) ne génère **pas** de voix : il nettoie un audio déjà existant (bruit, clics, dynamique, niveau) avec FFmpeg. La génération locale facultative Kokoro appartient à `tools/generate-kokoro-fr.py`, exécuté par le venv `.venv-kokoro` (`kokoro-onnx` 0.6.1 + poids `models/kokoro/kokoro-v1.0.onnx` et `voices-v1.0.bin`), déclaré comme option agent `audio.kokoro-fr`; la politique d’autorisation ci-dessus s’applique à chaque lancement.

Le nettoyage est aussi disponible comme entrée agent `audio.voice-polish`. La source reste intacte; choisir un nouveau chemin de sortie. Sans `--force`, le script refuse d’écraser un fichier existant.

Les paramètres `Origine`, `Cadence` et `Traitement de la ronflette` apparaissent sous forme de listes de choix dans le gestionnaire de scripts; les valeurs sont aussi contrôlées dans le registre.

```powershell
$productionDir = "project/<projectId>/production" # Remplacer <projectId> par l’identifiant du projet courant.
pnpm run voice:polish -- --input "$productionDir/voix-source.wav" --output "$productionDir/voix-propre.wav" --voice-source generated --voice-pace normal --report "$productionDir/voix-propre.json"
```

```powershell
pnpm run voice:kokoro-fr -- --project-id 00000006 `
  --input inputText=project\00000006\production\narration.txt `
  --input outputWav=project\00000006\production\voix-off.wav `
  --input authorization=demande-explicite `
  --input voice=ff_siwis --input speed=1.15 --input pause=0.12
```

Cette commande passe par le gestionnaire de scripts : le texte et la voix sont exécutés avec le même bail RAM/CPU partagé que les autres tâches. Pour appeler le fichier Python directement, il faut fournir un bail valide; le chemin pris en charge est `pnpm run voice:kokoro-fr`. Le gestionnaire et le script exigent une source d’autorisation (`demande-explicite` ou `permission-explicite`); ce champ évite l’oubli, et l’agent doit vérifier dans la conversation que la demande ou l’autorisation existe réellement.

Contrôles et pièges vérifiés le 2026-09-27 sur le dossier `00000006` :

- **Calibrer la cadence avant toute narration complète.** La vitesse par défaut du script (0,95) produit un débit plus lent que celui d’une piste de légendes existante. Mesurer d’abord le débit imposé par le brouillon : `caractères ÷ somme des durées des segments de textes`. Sur `0927`, il fallait 20,4 car/s alors que Kokoro à 1,0 sort 17,5 car/s. Le couple `--speed 1.15 --pause 0.12` a ramené deux fenêtres testées à +2,4 % et −0,4 % de leur cible. Sans ce calibrage, une narration de 19 minutes dérive de plusieurs minutes et ne correspond plus aux sous-titres.
- **Le texte d’une légende automatique n’est pas un script.** Les segments de `recognize_text` coupent les phrases (`368` sur `609` sans ponctuation finale) et cassent l’élision (`n 'a`, `c 'est`) dès qu’un mot traverse une jointure de segment : regrouper par phrase et recoller les élisions **avant** la synthèse, sinon la voix bute sur chaque apostrophe.
- **Vérifier les erreurs de transcription avant de parler.** Le corpus portait des noms propres incohérents (`Anthropx`, `Anthropique`, `Entropique` pour une même entité, `bord en avant` pour `bond en avant`). Une voix off lirait l’erreur à haute voix : la correction du texte doit être décidée puis propagée aux segments de sous-titres, sinon l’audio et l’écran divergent.
- **Aucune narration complète sans audition validée.** La règle héritée de `memory/2026-09-09/voice-edge-tts-rejected.md` reste active : produire un extrait représentatif (une ouverture **et** un passage chiffré), l’exposer dans le centre de résultats de `/tools`, attendre l’accord explicite de l’utilisateur. Les fichiers marqués `rejected` ou `interdit` ne doivent jamais être réutilisés, même s’ils sont techniquement corrects.
- Le moteur TTS intégré au serveur de parole (`engine: "edge-tts"`, voix `fr-FR-RemyMultilingualNeural`, `VivienneMultilingualNeural`) passe par un service en ligne de Microsoft et impose des indices mot à mot ; `edge-tts` est gratuit mais dépend du réseau, et la voix `fr-FR-DeniseNeural` est bannie du projet.

## Préparer des auditions avec les voix de `/tools?tool=voice`

`voice:audition` appelle le même moteur TTS que le parcours Voix pour les choix français Rémy, Vivienne et Henri. Il prend un manifeste propre au projet contenant autant d’extraits que nécessaire, génère les combinaisons voix/profil de façon séquentielle, copie chaque MP3 sous `public/production/` et enregistre un artefact audio par extrait dans le centre de résultats `/tools`. Chaque artefact conserve le texte d’audition comme prompt copiable. L’audition tolère des timecodes mot par mot incomplets, les signale dans ses métadonnées et ne fournit pas de sous-titres synchronisés; ces MP3 ne sont pas prêts à être insérés dans la timeline. Le parcours TTS normal garde son contrôle strict. Le script refuse un extrait de plus de 20 000 caractères et vérifie le lien entre le dossier, le projet Studio actif et l’artefact; il ne crée pas de narration complète ni n’écrit dans CapCut.

Exemple PowerShell pour le dossier `00000006` :

```powershell
$env:TRACK_AGENT_SCRIPT_OWNER = "local-dev-user"
pnpm run voice:audition -- --project-id projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d `
  --input manifestPath=project\00000006\production\voice-audition-manifest.json `
  --input voices=all --input profile=natural
```

Dans le gestionnaire de scripts ouvert depuis `/tools`, le contexte de compte et de projet est transmis automatiquement; ne pas renseigner `TRACK_AGENT_SCRIPT_OWNER` dans ce parcours. Utiliser deux extraits courts représentatifs, dont un passage chiffré. Une narration complète attend toujours l’écoute et la validation explicite de l’utilisateur.

## Incruster des illustrations animées par-dessus une vidéo (overlay)

Pour illustrer en direct les propos d'une vidéo déjà montée (vidéo source jamais masquée), la chaîne overlay est réutilisable pour tout projet :

1. Extraire la narration horodatée du brouillon (textes + timings de la piste texte) et définir les scènes dans `project/<id>/production/overlay-manifest.json` (positions absolues en secondes, palettes, beats). Voir `project/00000005/production/overlay-manifest.json` comme exemple.
2. Rendre les scènes (fond transparent, ProRes 4444 alpha) :

   ```powershell
   pnpm run video:overlay-render -- --project 00000005 [--scene 2] [--preview]
   ```

   Le script rend chaque scène via Remotion (`remotion/overlay-illustrations-index.tsx`, composition `OverlayIllustrations` pilotée par props), vérifie chaque MOV avec `ffprobe`, puis écrit `production/overlay-render-report.json` et `production/capcut-overlay-manifest.json`.

3. Fermer CapCut puis incruster à positions absolues :

   ```powershell
   pnpm run capcut:overlay-insert -- --project-id 00000005 --input manifestPath=project/00000005/production/capcut-overlay-manifest.json
   ```

   Le script ajoute UNE nouvelle piste vidéo (segments placés à `startSeconds`, jamais concaténés), copie les médias dans le dossier interne du brouillon, contrôle les 4 miroirs de timeline, préserve strictement les pistes existantes et restaure les snapshots en cas d'échec.

4. Produire l'aperçu composé pour relecture humaine depuis l'interface :

   ```powershell
   pnpm run video:overlay-preview -- --project 00000005
   ```

   L’aperçu superpose les MOV alpha sur la vidéo source du brouillon dans une seule commande FFmpeg et une seule passe d’encodage; chaque scène est décalée selon son horodatage du manifeste, tandis que les intervalles sans overlay laissent apparaître la vidéo source. Le résultat est écrit dans `public/demos/<id>-overlay-preview.mp4`. Aucune écriture dans CapCut. `--limit 15` plafonne la durée totale à 15 secondes; `--out work/mon-aperçu.mp4` permet de choisir un fichier de sortie, qui est remplacé s’il existe déjà. La cadence constante du manifeste est imposée au MP4 final.

Les scènes sont des composants génériques pilotés par le manifeste : `counter` (compteur 0 → cible), `badge` (anneau de progression), `stairs` (escalier d'étapes), `status-card` (carte + pastille de statut), `compare-bars` (N barres comparatives nommées, idéal pour une réaction documentée : scores, prix, durées) et `stat-big` (un seul chiffre mis en avant : pourcentage, durée, année, quantité). Changer les textes, couleurs, durées et positions dans le manifeste suffit pour un autre projet. Positions disponibles : `bottom-left`, `bottom-right`, `bottom`, `center`, et le tiers supérieur `top`, `top-left`, `top-right` — à privilégier quand la piste de sous-titres du brouillon est centrée en bas, pour ne jamais la couvrir.

- `compare-bars` reçoit `elements` : `title`, `unit`, `decimals`, `bars: [{ label, value }]`, `maxValue` (facultatif), `delta` (badge, facultatif) et `lowerIsBetter` (true quand la plus petite valeur est la victoire — prix, durée — pour mettre en avant la bonne barre au lieu du maximum). Chaque scène doit déclarer explicitement `kind` et `elements` dans le manifeste : les replis `mapKind`/`defaultElements` du script de rendu ne couvrent que l'ancien projet `00000005`.
- `stat-big` reçoit `elements` : `kicker` (sur-titre), `value` (nombre), `prefix` (ex. `-` pour une baisse), `unit` (ex. ` HEURES`, ` %`), `decimals`, `suffix` (facultatif) et `caption` (ligne secondaire). Le chiffre s'anime de 0 vers `value` puis soulignement accent.

**Blocage connu — piste de fond de base** : `capcut-overlay-insert` exige qu'UNE piste vidéo existe déjà dans le brouillon (`source.tracks.some(type === "video")`) et place toujours la nouvelle piste par-dessus (`render_index + 1`, `has_alpha: true`). Un brouillon sans aucun média (que des textes, comme `0927`) refuse donc l'insertion, et les cartes flotteraient sur la transparence. Il faut d'abord créer une piste de fond opaque en position de base (`render_index` minimal, `has_alpha: false`) — ce qu'aucun outil actuel ne fait. À outiller avant toute insertion réelle dans CapCut.

Leçons de la première production (à réutiliser) :

- ProRes 4444 alpha via Remotion exige `imageFormat: "png"` ET `pixelFormat: "yuva444p10le"` explicitement ; vérifier le pix_fmt réel avec ffprobe (`yuva*` attendu).
- Un MOV alpha est validé en extrayant son canal alpha (`ffmpeg -vf alphaextract`) : le contenu doit y apparaître, sinon l'incrustation serait invisible ou inversée.
- Composer l'aperçu par segments fenêtres puis concat par le FILTRE `concat` (pas le demuxer) : les étiquettes de flux doivent être `[i:v][i:a]` avec l'index réel d'entrée, sinon le filtre échoue silencieusement sur certains builds.
- ffmpeg-static Windows peut n'avoir ni `libx264` ni encoder de JPEG : utiliser `libopenh264` et le PNG. Depuis le 2026-09-27, `--preview` n'échoue plus jamais le rendu : si l'aperçu MP4 échoue (ex. `libx264` absent), le script `video:overlay-render` bascule sur une image PNG composée (décodage ProRes → PNG, sans `libx264`), et si celle-ci échoue aussi, il consigne un avertissement dans le rapport et continue — un `.mov` valide, le `overlay-render-report.json` et le `capcut-overlay-manifest.json` sont toujours écrits.

## Rendre les outils plus rapides pour les prochains agents

- Appeler les scripts répertoriés au lieu de reconstruire les mêmes étapes à la main.
- Garder les scripts génériques pilotés par manifeste. Les identifiants et décisions créatives propres au projet restent dans son dossier.
- Pour ajouter une étape commune, l’ajouter à `package.json`, à `tools/agent-script-registry.mjs` et à ce guide.
- Avant plusieurs tâches simultanées, consulter le budget avec `pnpm run scripts:resources`. L’ordonnanceur partagé estime la RAM et les threads CPU, garde par défaut 8192 Mio libres pour le système et met les rendus en file quand ce plancher ne peut pas être préservé.
- Déclarer `resources: { profile, memoryMiB, cpuThreads, locks }` pour un nouveau rendu du registre. Un script vidéo lancé directement doit prendre un bail dans `tools/resource-scheduler.mjs`, transmettre l’environnement du bail à ses processus enfants et limiter explicitement les threads si l’outil le permet.
- Les besoins RAM déclarés sont des estimations d’admission; aucun profil de pic mémoire n’a encore été mesuré sur les productions complètes. Réduire ou augmenter les estimations après profilage comparatif, sans annoncer un pic réel avant mesure.
- Ne jamais écrire directement dans les JSON CapCut avec un script ad hoc; étendre l’exporteur protégé et mettre à jour ses consignes si un cas d’usage réutilisable manque.
- Ne jamais utiliser le navigateur. Piloter les outils avec des scripts, API et CLI déjà installés.
