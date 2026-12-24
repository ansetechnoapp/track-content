---
name: google-gemini-tts
description: Générer une voix off française avec les voix Gemini 3.8 de Google dans Track Content (moteur n°1 prioritaire pour la qualité humaine sur les chaînes publiques lorsque la clé Free Tier est configurée). Trois accès distincts : Voice Studio natif (editing-studio audio voice / Studio → Audio → Voix), API Gemini via tools/gemini-tts-runner.mjs, ou démo Cloud en CEF via tools/gemini-tts-demo.mjs.
metadata:
  source: track-content-repo
---

# Voix Google Gemini dans Track Content

Parcours vocal à trois accès : **modale native Gemini** dans l’atelier Audio, **API Gemini Developer** (fichier WAV déterministe) et **démo Cloud pilotée en CEF** (écouter puis récupérer le fichier). Edge reste séparé. Les parcours API et natif visent Gemini Developer / AI Studio; la page `cloud.google.com/text-to-speech` est une démo Cloud distincte et n’est pas le service gratuit visé.

Dans le catalogue du Studio, ce skill appartient à **Audio → Skills → Sites & Voix**.

Appliquer le budget du fichier [02](../../../memory/agents/02-budget-automatisation.md), la politique vocale du fichier [03](../../../memory/agents/03-video-capcut-medias.md) et le [contrat navigateur](../../../native/track-content-desktop/docs/agent-first/live-control.md#contrôle-général-du-navigateur). Les détails d'API sont dans [references/contrat-api.md](references/contrat-api.md) et la séquence CEF dans [references/pilotage-cef.md](references/pilotage-cef.md).

## Frontières de ce parcours

- **Priorité n°1 pour la qualité humaine (politique du 21 décembre 2026).** Dès que `editing-studio audio voice status` renvoie `geminiKeyConfigured: true`, **Gemini 3.8 TTS (`gemini-3.8-flash-tts`)** est le moteur prioritaire sur les chaînes publiques Track Content (autorisation permanente `permission-explicite`). Edge TTS devient le **repli n°2** (absence de clé, HTTP 429 bloquant, ou demande explicite). Un script client non publié / confidentiel exige toujours un signalement et un accord préalable avant envoi sur le Free Tier.
- **Casting initial (nouvelle chaîne, `activeChannelVoiceId == null`).** Lancer `editing-studio audio voice plan` puis `generate-batch` sur **6 voix Gemini 3.8 contrastées par défaut** (extensible jusqu’à 10 voix max), `purpose: "audition"`, `masteringProfile: "documentary_warm"`, `style: ""`. Ne pas proposer une voix Edge isolée quand Gemini est disponible.
- **La modale native Gemini est distincte de la modale Edge et de `audio.tts-generate`.** Gemini TTS ne renvoie aucun repère mot à mot ; l'audit strict de `tools/native-tts-runner.mjs` refuserait donc le résultat. Le livrable est un WAV autonome importé par l'import officiel du Studio.
- **Il ne produit pas de sous-titres mot à mot.** Aucun outil de transcription n'est branché ici. Si la timeline exige un calage phrase à phrase, le produire par une étape séparée et le dire avant de générer.
- **Aucun argent.** Free tier uniquement. Si la page ou le service réclame une carte, un abonnement ou un crédit, arrêter et signaler, sans contourner.

## Modale native et API Gemini Developer

1. Depuis **Studio de montage → Audio → Sources**, choisir **Générer avec Google Gemini**. La modale sépare l'essai de 1 500 caractères de la narration complète, exige leur écoute et validation distinctes, puis insère par l'import officiel sur une piste **Voix** existante et déverrouillée.
2. La modale indique que chaque clic de génération transmet le texte à Google; les entrées/sorties du free tier peuvent être utilisées pour améliorer les produits Google et examinées par des personnes. Le clic explicite sur **Tester la voix** ou **Générer la narration** autorise cette requête. Ne jamais lancer de ping caché. Ne jamais confondre le précontrôle `dryRun` avec une validation de la clé.
3. La clé n'a aucun champ dans la modale. Le runner prend `GEMINI_API_KEY` du processus, puis, sous Windows, de la variable d'environnement utilisateur si le processus n'en hérite pas. Cette variable du profil Windows est stockée en clair; ne pas la copier dans le dépôt, les paramètres du script, les journaux ou les reçus.
4. Relire le projet et la composition actifs. Si le service exige une carte ou un paiement, arrêter sans basculer vers Cloud TTS.
5. Préparer les consignes de style en **anglais**, même pour un texte français. En terminal, lancer d'abord un `--dry-run` pour compter les morceaux avant tout appel consommant du quota. La commande est déclarée sous `audio.gemini-tts` (`dryRun=true` pour le précontrôle) :

   ```powershell
   node tools/gemini-tts-runner.mjs --input <narration.txt> --output <voix-off.wav> --voice Kore --style "calm and documentary" --max-chars-per-chunk 600 --user-authorization demande-explicite --dry-run
   ```

   `--user-authorization` est obligatoire et vaut `demande-explicite` ou `permission-explicite` : c'est la trace que l'utilisateur a bien choisi Google pour ce texte.

6. Retirer `--dry-run` pour générer. Le découpage se fait sur les fins de phrase puis les espaces; le style est redéclaré à chaque morceau, donc réécouter les coutures.
7. Contrôler le rapport : `durationSeconds`, `bytes`, `sha256`, et `wordCues: false` attendu. Écouter le fichier avant de le proposer.

Un seul modèle par défaut, `gemini-3.8-flash-tts`. Les noms de modèles et de voix tournent : relire la liste du service avant d'affirmer qu'une voix existe.

## Démo Cloud pilotée en CEF

À utiliser pour entendre et choisir une voix à l'oreille, ou quand aucune cle n'est configurée. Le pilote est `tools/gemini-tts-demo.mjs` : il règle le texte, la consigne de style, le modèle, la langue et la voix dans la page, clique `SPEAK IT`, attend l'état final et écrit le WAV que la page tient en mémoire.

```powershell
node tools/gemini-tts-demo.mjs --text <narration.txt> --output <voix-off.wav> --voice Achernar --language fr-fr --style "calm and documentary" --user-authorization demande-explicite --dry-run
```

Retirer `--dry-run` pour générer ; `--capture-only` récupère un audio déjà produit sans recliquer. La commande est déclarée dans le registre agent sous `audio.gemini-tts-demo`. Le détail du contrat de page et des arrêts est dans [references/pilotage-cef.md](references/pilotage-cef.md).

- La page utile est `https://cloud.google.com/text-to-speech` ; la démo est une iframe `www.gstatic.com/cloud-site-ux/text_to_speech/text_to_speech.min.html`, que le pilote ouvre directement pour que le DOM soit accessible sans traverser une iframe cross-origin.
- Récupération déterministe : l'application Polymer expose `ts-app.__data.audio.content.src` sous la forme `data:audio/wav;base64,…` et `ts-app.__data.requestObject` (corps réellement envoyé). Aucun dossier de téléchargements à surveiller.
- Plafond de page : **4 000 octets** pour le texte et **4 000 octets** pour la consigne de style, par requête. Une narration longue se découpe.
- Une vérification humaine `reCAPTCHA` (ou `BROWSER_MANUAL_HANDOFF`) arrête le pilote. **Laisser l'humain terminer** dans la fenêtre Track Content, reprendre `browser-mode controlled`, puis relancer. Aucun défi n'est automatisé, aucune boucle de clics.
- La démo est une page publique d'évaluation : ne pas la présenter comme un service de production, ne pas y envoyer un script client non publié, et ne pas en faire un repli automatique.
- L'endpoint que la page montre derrière « Show request » (`texttospeech.googleapis.com/v1beta1/text:synthesize`) exige la facturation activée et facture les voix Gemini : il reste **interdit** par la politique vocale (free tier seul), avec ou sans cle.

## Déposer et relire

Pour un agent CLI, le chemin existant est `media list <project-id>`, puis `media validate <request.json>` et `media save <request.json>` pour inscrire le WAV local au catalogue, en conservant **toutes** les entrées existantes et la révision lue. Relire ensuite `media list` et `editing-studio timeline show`, puis appeler `editing-studio timeline insert-media <request.json>` avec les deux révisions, le `media_id`, la piste Voix et `audio_kind: "voiceover"`. Le schéma et la procédure sont dans [le guide CLI agent](../../../native/track-content-desktop/docs/agent-first-cli.md#construire-une-composition-dans-timeline). Ce chemin n’a pas encore été qualifié de bout en bout pour Gemini; ne pas présenter un WAV produit comme déjà inséré ou approuvé.

Toujours passer par l'import officiel du Studio (`import_composition_asset` ou l'onglet Médias), qui copie dans `assets\{uuid}.wav`, calcule le SHA-256 et enregistre le chemin absolu. Un chemin vers `project/...` ou relatif donne « Le lecteur n'ouvre que des médias publiés dans le dossier Desktop contrôlé du Studio » et un lecteur noir. Si l'import officiel est indisponible, arrêter et signaler le blocage; ne pas écrire directement dans SQLite ni modifier les assets ou la composition à la main.

Consigner : modèle et voix réellement employés, consigne de style envoyée, texte exact, nombre de morceaux, fichier et empreinte, durée, mode utilisé, et la décision de revue. Ne marquer comme éprouvées que les étapes réellement exécutées.

## Avant d'utiliser le free tier avec un texte client

Le free tier de l'API Gemini autorise Google à utiliser les entrées et les sorties pour améliorer ses produits, avec relecture humaine possible. Pour un script client non publié, signaler ce point et recueillir l'accord de l'utilisateur avant d'envoyer le texte. Cet accord se consigne dans `--user-authorization` (`permission-explicite` après la signalement, `demande-explicite` quand l'utilisateur a nommé Google lui-même) ; le script refuse de partir sans.
