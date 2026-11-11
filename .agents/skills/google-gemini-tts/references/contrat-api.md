# Contrat API Gemini TTS

Forme relevée sur la documentation officielle de génération vocale Gemini le 2026-11-10. Les noms de modèles et de voix tournent : relire le service avant d'affirmer.

## Appel

- `POST https://generativelanguage.googleapis.com/v1beta/interactions`
- En-têtes : `x-goog-api-key: $GEMINI_API_KEY` et `content-type: application/json`
- La cle vient de l'environnement. Elle n'est écrite dans aucun fichier du dépôt, aucun journal, aucun reçu, aucun rapport.

```json
{
  "model": "gemini-3.8-flash-tts",
  "input": [{
    "type": "user_input",
    "content": [{
      "type": "text",
      "text": "Texte à lire.",
      "annotations": [{ "type": "speech_metadata", "style": "calm and documentary" }]
    }]
  }],
  "response_format": { "type": "audio", "mime_type": "audio/wav", "sample_rate": 24000 },
  "generation_config": { "speech_config": [{ "voice": "Kore" }] }
}
```

- L'audio sort en base64 dans `steps[]` de type `model_output`, bloc `content[]` de type `audio`, champ `data`.
- Format par défaut en unary : WAV 24 kHz, mono, 16 bits PCM. Le streaming renvoie du `audio/l16` sans en-tête.
- `tools/gemini-tts-runner.mjs` exige un RIFF/WAVE. Un bloc sans en-tête est refusé plutôt que ré-empaquété à un taux supposé : un mauvais taux produirait un audio accéléré ou ralenti sans message d'erreur.

## Modèles et voix

Modèles TTS cités par la documentation : `gemini-3.8-flash-tts`, `gemini-3.8-flash-lite-tts`, `gemini-3.1-flash-tts-preview`, `gemini-2.5-pro-preview-tts`.

Voix préconstruites : trente noms d'étoiles, appariées au genre et non à la locale — Achernar, Achird, Algenib, Algieba, Alnilam, Aoede, Autonoe, Callirrhoe, Charon, Despina, Enceladus, Erinome, Fenrir, Gacrux, Iapetus, Kore, Laomedeia, Leda, Orus, Pulcherrima, Puck, Rasalgethi, Sadachbia, Sadaltager, Schedar, Sulafat, Umbriel, Vindemiatrix, Zephyr, Zubenelgenubi. La détection de langue est automatique : aucun champ de locale dans la requête, donc `fr-FR` s'obtient par le texte lui-même.

Énumération : `GET /v1beta/voices` avec filtres `language_code`, `gender`, `type`, `search`, `page_size`.

## Limites

- Le plafond qui serre en premier est la durée audio, pas le nombre de caractères. Découper avant.
- `--max-chars-per-chunk` vaut 6 000 par défaut, réglable de 200 à 20 000. Le découpage se fait sur `.`, `!`, `?` ou saut de ligne, jamais en pleine phrase.
- Un texte de 20 000 caractères en français donne environ 17 à 18 minutes de parole, soit plusieurs morceaux.
- Le style est redéclaré à chaque morceau : les coutures se réécoutent, une voix peut dériver d'un morceau à l'autre.

## Consignes de style et balises

- `annotations[].style` est le champ « Style instructions » de la page Google. Écrire la consigne en anglais, même pour un texte français.
- Balises inline dans le texte : `[sigh]`, `[laughing]`, `[uhm]`, `[sarcasm]`, `[robotic]`, `[shouting]`, `[whispering]`. Statut Preview, sous conditions d'offres non finalisées.
- `gemini-3.8-*` remplace le prompt texte libre par `speech_metadata.style` structuré et passe des balises `[...]` aux chevrons `<...>`. Relire la page de migration avant de réutiliser un script écrit pour `gemini-3.1-flash-tts-preview`.
- Pas de SSML, pas de `pitch` ni `speakingRate` documentés comme efficaces sur ces modèles : la cadence se pilote par le style.

## Le corps montré par la page de démo Cloud (paid)

La page `cloud.google.com/text-to-speech` affiche sous « Show request » un corps différent, destiné à l'API Cloud Text-to-Speech :

```json
POST https://texttospeech.googleapis.com/v1beta1/text:synthesize
{
  "input": { "text": "...", "prompt": "Read aloud in a warm, welcoming tone." },
  "voice": { "languageCode": "fr-fr", "name": "Achernar", "modelName": "gemini-3.1-flash-tts-preview" },
  "audioConfig": { "audioEncoding": "LINEAR16", "pitch": 0, "speakingRate": 1 }
}
```

La réponse porte `audioContent`, un base64 du WAV demandé. Relevé en session réelle le 2026-11-10 (`ts-app.__data.requestObject`), identique à celui que la démo envoie via son proxy.

Cette surface **n'est pas utilisée par ce parcours** : elle exige la facturation activée sur un projet Google Cloud et les voix Gemini y sont facturées au token, sans quota gratuit. La politique vocale n'autorise que le free tier, sans carte. Le corps sert uniquement de référence quand l'utilisateur veut reproduire à l'identique une configuration vue dans la démo.

## Free tier — ce qui est accepté en l'employant

- Gratuit, sans carte : un compte neuf démarre sur le free tier, AI Studio crée une cle par défaut après acceptation des conditions.
- **Les entrées et sorties servent à améliorer les produits Google, avec relecture humaine possible.** À signaler avant tout texte client non publié.
- Un projet non vérifié peut renvoyer `403 FREE_TIER_VERIFICATION_REQUIRED` ; créer une nouvelle cle dans le même projet ne contourne pas la vérification.
- Les quotas du free tier ne sont plus publiés sous forme de table ; ils se lisent dans AI Studio. Les previews TTS ont déjà produit des `403 permission denied` en accès réel.
- Depuis mai 2026, les nouvelles clefs AI Studio sont des authorization keys liées à un compte de service, et l'API refuse les clefs standard non restreintes.
- Une cle dans un binaire distribué est une cle publique. Ce parcours reste donc un parcours de poste local, pas de produit mutualisé.

## Non vérifié

- Aucun appel réseau réel n'a encore été exécuté depuis Track Content sur l'endpoint `generativelanguage` : la forme du corps de requête et le chemin de réponse ci-dessus viennent de la documentation, pas d'une observation. Le premier essai connecté doit confirmer, puis corriger cette page. Le corps `texttospeech.googleapis.com` ci-dessus, lui, a été observé sur la page de démo.
- La qualité française de chaque voix étoilée n'est pas documentée : elle s'éprouve à l'oreille.
- Latence, quotas effectifs et disponibilité réelle des modèles preview : non mesurés.
