---
name: google-gemini-tts
description: Générer une voix off française avec les voix Gemini de Google dans Track Content, par deux facultés — API Gemini (cle AI Studio, free tier, sans moyen de paiement) via tools/gemini-tts-runner.mjs, ou pilotage CEF de la page de démonstration Google Text-to-Speech via tools/gemini-tts-demo.mjs, qui écrit le WAV exposé par la page. Utiliser quand l'utilisateur demande explicitement une voix Google/Gemini, une consigne de style (Style instructions) ou les voix étoilées (Kore, Puck, Achernar…). Ne remplace jamais Edge TTS automatiquement et ne passe pas par le modal « Générer une voix TTS ».
---

# Voix Google Gemini dans Track Content

Parcours de production vocal à deux facultés : **API** (déterministe, fichier livré) et **CEF** (écouter et choisir à l'oreille sur la page Google, puis récupérer le fichier). Les deux produisent un fichier audio autonome, importé ensuite dans le Studio.

Dans le catalogue du Studio, ce skill appartient à **Audio → Skills → Sites & Voix**.

Appliquer le budget du fichier [02](../../../memory/agents/02-budget-automatisation.md), la politique vocale du fichier [03](../../../memory/agents/03-video-capcut-medias.md) et le [contrat navigateur](../../../native/track-content-desktop/docs/agent-first/live-control.md#contrôle-général-du-navigateur). Les détails d'API sont dans [references/contrat-api.md](references/contrat-api.md) et la séquence CEF dans [references/pilotage-cef.md](references/pilotage-cef.md).

## Frontières de ce parcours

- **Il ne remplace pas Edge TTS.** Edge reste le moteur par défaut du modal. Ce parcours s'ouvre seulement sur demande explicite de l'utilisateur pour une voix Google ou une consigne de style. Une panne Edge TTS n'est pas une autorisation.
- **Il ne passe pas par le modal ni par `audio.tts-generate`.** Gemini TTS ne renvoie aucun repère mot à mot ; l'audit strict de `tools/native-tts-runner.mjs` refuserait donc le résultat. Le livrable est un WAV autonome importé par `import_composition_asset`, comme Kokoro et VoiceBooking.
- **Il ne produit pas de sous-titres mot à mot.** Aucun outil de transcription n'est branché ici. Si la timeline exige un calage phrase à phrase, le produire par une étape séparée et le dire avant de générer.
- **Aucun argent.** Free tier uniquement. Si la page ou le service réclame une carte, un abonnement ou un crédit, arrêter et signaler, sans contourner.

## Faculté 1 — API Gemini

1. Récupérer le texte depuis la composition active ou le script fourni. Relire la `projectId` du projet sélectionné.
2. Vérifier la cle : `GEMINI_API_KEY` dans l'environnement. L'absence de cle arrête la génération ; ne la écrit jamais dans un fichier du dépôt, un journal ou un reçu.
3. Préparer les consignes de style en **anglais**, même pour un texte français : c'est la langue que la documentation recommande pour les balises et le style hors anglais. Relire le [contrat](references/contrat-api.md) pour les balises inline `[sigh]`, `[laughing]`, `[whispering]`, statut Preview.
4. Lancer d'abord un `--dry-run` pour voir le nombre de morceaux avant tout appel consommant du quota. La commande est déclarée dans le registre agent sous `audio.gemini-tts` (`dryRun=true` pour le précontrôle) ; en terminal :

   ```powershell
   node tools/gemini-tts-runner.mjs --input <narration.txt> --output <voix-off.wav> --voice Kore --style "calm and documentary" --max-chars-per-chunk 600 --user-authorization demande-explicite --dry-run
   ```

   `--user-authorization` est obligatoire et vaut `demande-explicite` ou `permission-explicite` : c'est la trace que l'utilisateur a bien choisi Google pour ce texte.

5. Retirer `--dry-run` pour générer. Le découpage se fait sur les fins de phrase ; le style est redéclaré à chaque morceau, donc réécouter les coutures.
6. Contrôler le rapport : `durationSeconds`, `bytes`, `sha256`, et `wordCues: false` attendu. Écouter le fichier avant de le proposer.

Un seul modèle par défaut, `gemini-3.8-flash-tts`. Les noms de modèles et de voix tournent : relire la liste du service avant d'affirmer qu'une voix existe.

## Faculté 2 — pilotage CEF de la page de démonstration Google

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

Toujours passer par l'import officiel du Studio (`import_composition_asset` ou l'onglet Médias), qui copie dans `assets\{uuid}.wav`, calcule le SHA-256 et enregistre le chemin absolu. Un chemin vers `project/...` ou relatif donne « Le lecteur n'ouvre que des médias publiés dans le dossier Desktop contrôlé du Studio » et un lecteur noir. Si l'import officiel est indisponible, arrêter et signaler le blocage; ne pas écrire directement dans SQLite ni modifier les assets ou la composition à la main.

Consigner : modèle et voix réellement employés, consigne de style envoyée, texte exact, nombre de morceaux, fichier et empreinte, durée, mode utilisé, et la décision de revue. Ne marquer comme éprouvées que les étapes réellement exécutées.

## Avant d'utiliser le free tier avec un texte client

Le free tier de l'API Gemini autorise Google à utiliser les entrées et les sorties pour améliorer ses produits, avec relecture humaine possible. Pour un script client non publié, signaler ce point et recueillir l'accord de l'utilisateur avant d'envoyer le texte. Cet accord se consigne dans `--user-authorization` (`permission-explicite` après la signalement, `demande-explicite` quand l'utilisateur a nommé Google lui-même) ; le script refuse de partir sans.
