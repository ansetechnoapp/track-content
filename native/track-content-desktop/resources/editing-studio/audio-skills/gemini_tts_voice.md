# Skill Audio : Voix Google Gemini (interface native, API ou page pilotée)

## Intention artistique & fonctionnelle
Ce skill donne accès aux voix Gemini de Google pour une voix off française, avec trois parcours : la **modale native** dans Studio → Audio → Sources, l'**API Gemini** (un fichier WAV livré) et le **pilotage CEF** de la page Google (écouter puis récupérer le fichier). Il apporte ce qu'Edge TTS n'a pas : trente voix nommées et une consigne de style en langage naturel (`Style instructions`).

Le parcours complet, les détails de requête et la séquence CEF sont dans le skill dépôt `.agents/skills/google-gemini-tts/SKILL.md` et son contrat d'API `.agents/skills/google-gemini-tts/references/contrat-api.md`. La politique vocale garde son autorité dans `memory/agents/03-video-capcut-medias.md` § Voix de synthèse.

## Frontières de ce parcours
- **Edge TTS reste le moteur par défaut** du modal « Générer une voix TTS » et de toute narration courante. Ce skill ne s'ouvre que sur demande explicite de l'utilisateur pour une voix Google ou une consigne de style. **Une panne Edge TTS n'est pas une autorisation.**
- **La modale Gemini est un parcours distinct** dans **Studio de montage → Audio → Sources**, à côté du bouton Edge. Elle n'utilise pas `audio.tts-generate` : Gemini ne renvoie aucun repère mot par mot, donc aucun SRT mot à mot n'est produit.
- **Aucun argent.** Free tier AI Studio uniquement. Si la page ou le service réclame une carte, un abonnement ou un crédit, arrêter et signaler, sans contourner.
- **Le texte sort de la machine.** Les conditions du free tier, telles que documentées, autorisent Google à réutiliser les entrées et les sorties, avec relecture humaine possible. Pour un script client non publié, signaler ce point et recueillir l'accord avant l'envoi.

## Faculté 1 — API Gemini
1. **Clé** : `GEMINI_API_KEY` du processus, puis variable d'environnement utilisateur Windows si elle n'est pas héritée. La variable utilisateur est stockée en clair; ne jamais écrire la clé dans un fichier du dépôt, un journal, les paramètres de script ou un reçu. La modale ne demande pas de la ressaisir.
2. **Précontrôle sans quota** : lancer d'abord `--dry-run` pour voir le nombre de morceaux.
3. **Génération** : la commande est déclarée dans le registre agent sous `audio.gemini-tts` ; en terminal, `node tools/gemini-tts-runner.mjs --input <narration.txt> --output <voix-off.wav> --voice Kore --style "calm and documentary" --max-chars-per-chunk 600 --user-authorization demande-explicite`.
4. **`--user-authorization` est obligatoire** et vaut `demande-explicite` (l'utilisateur a nommé Google) ou `permission-explicite` (accord donné après signalement). C'est une trace, pas une preuve : vérifier que la demande existe réellement dans la conversation.
5. **Rapport** : contrôler `durationSeconds`, `bytes`, `sha256` et `wordCues: false` attendu, puis réécouter le fichier avant de le proposer.

Le découpage privilégie les fins de phrase, puis les espaces ; une phrase ou un mot trop long peut être coupé pour respecter le plafond. Le style est redéclaré à chaque morceau : les coutures s'écoutent et une voix peut dériver d'un morceau à l'autre.

## Voix Gemini
Trente noms d'étoiles, appariées au genre et non à la locale. La détection de langue est automatique : aucun champ de locale dans la requête, le français s'obtient par le texte lui-même. Les noms tournent avec les versions du service — relire la liste exposée par Google avant d'affirmer qu'une voix existe.

- **Féminines** : Kore (★ défaut), Leda, Zephyr, Aoede, Achernar, Callirrhoe, Despina, Erinome, Laomedeia, Pulcherrima, Schedar, Sulafat, Vindemiatrix.
- **Masculines** : Puck (★ défaut), Charon, Fenrir, Algieba, Alnilam, Enceladus, Iapetus, Orus, Rasalgethi, Sadachbia, Sadaltager, Umbriel, Zubenelgenubi, Achird, Algenib, Autonoe, Gacrux.

## Consignes de style et balises Gemini 3.8

Écrire la consigne de style en anglais, même pour une narration française. Garder cette consigne courte et l’utiliser pour le ton, l’émotion et la cadence de l’ensemble de la demande.

Pour les événements ponctuels dans le texte, employer les marqueurs anglais entre chevrons documentés par Google : <sigh>, <laugh>, <cough>, <breath>, <short pause> ou <long pause>. Les indications soutenues comme whispering ou speaking slowly vont dans la consigne de style. Le texte reste la transcription à prononcer : une indication en prose peut être lue.

Les formes entre crochets [sigh], [laughing] et [whispering] correspondent aux exemples des anciens modèles Gemini preview. La modale 3.8 ne les convertit pas en chevrons. Pour les balises moins familières, tester l’extrait de 1 500 caractères et écouter avant de générer la narration complète. Voir le [contrat API Gemini](../../../../../.agents/skills/google-gemini-tts/references/contrat-api.md) et la [documentation Google](https://ai.google.dev/gemini-api/docs/speech-generation).
## Faculté 2 — pilotage CEF de la page de démonstration Google
À utiliser pour choisir une voix à l'oreille, ou quand aucune cle n'est configurée. Le pilote `tools/gemini-tts-demo.mjs` règle le texte, la consigne de style, le modèle, la langue et la voix dans la page, clique `SPEAK IT`, attend la fin, puis écrit le WAV que la page tient en mémoire.

1. `node native/track-content-desktop/agent-control.mjs status` : fenêtre, profil demandé, état CEF. Réutiliser la session existante.
2. Précontrôle (aucun envoi) : `node tools/gemini-tts-demo.mjs --text <narration.txt> --output <voix-off.wav> --voice Achernar --language fr-fr --style "calm and documentary" --user-authorization demande-explicite --dry-run`. Retirer `--dry-run` pour générer ; `--capture-only` récupère un audio déjà produit.
3. La page utile est `https://cloud.google.com/text-to-speech`, dont la démo est l'iframe `www.gstatic.com/cloud-site-ux/text_to_speech/text_to_speech.min.html` ; l'ouvrir directement évite de traverser une iframe cross-origin.
4. Récupération : l'application expose `ts-app.__data.audio.content.src` (`data:audio/wav;base64,…`) et `ts-app.__data.requestObject` (corps réellement envoyé). Aucun dossier de téléchargements à surveiller. Le script vérifie l'en-tête RIFF/WAVE et refuse un autre format.
5. Plafond de la page : **4 000 octets** de texte et **4 000 octets** de consigne par requête. Une narration longue se découpe.
6. Un `reCAPTCHA` (`shouldShowCaptcha`) ou un `BROWSER_MANUAL_HANDOFF` arrête le pilotage. **Laisser l'humain terminer** dans la fenêtre Track Content, reprendre `browser-mode controlled`, redécouvrir les cibles, relancer. Aucune automatisation de CAPTCHA, aucune boucle de clics.
7. La démo est une page publique d'évaluation : ne pas y envoyer un script client non publié et ne pas la traiter comme un service de production. L'endpoint `texttospeech.googleapis.com/v1beta1/text:synthesize` qu'elle affiche exige la facturation et facture les voix Gemini : il reste interdit par la politique du free tier seul.

## Import et synchronisation dans le Studio
Le lecteur du Studio n'ouvre que les médias du dossier Desktop contrôlé (`%USERPROFILE%\.track-content\TrackContent\Desktop\editing-studio\{projectId}\compositions\{compositionId}\assets\`). Un `path` vers `project/...` ou relatif donne « Le lecteur n'ouvre que des médias publiés dans le dossier Desktop contrôlé du Studio. » et un lecteur noir.

Toujours passer par l'import officiel (onglet Médias / `import_composition_asset`), qui copie le WAV en `assets\{uuid}.wav`, calcule le SHA-256 et enregistre le chemin absolu. Si l'import officiel est indisponible, arrêter et signaler le blocage; ne pas écrire directement dans SQLite ni modifier les assets ou la composition à la main. Positionner ensuite le clip sur la piste voix off au minutage demandé.

## Ce qui est vérifié, et ce qui ne l'est pas
Le contrat de la page de démo (propriétés Polymer, bouton, `audio.state`, data URL WAV, `requestObject`) a été observé et exercé en session réelle le 2026-11-10. Le 2026-11-11, le runner local a aussi effectué un appel réel à l'API Gemini Developer (`gemini-3.8-flash-tts`, `Kore`) sur une phrase synthétique; l'utilisateur a écouté et validé ce résultat. La modale native ajoutée ensuite est compilée, mais un clic de génération/insertion depuis cette modale reste à vérifier après activation du build.
