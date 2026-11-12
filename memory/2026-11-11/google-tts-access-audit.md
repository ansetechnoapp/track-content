# Accès Google TTS et simplicité du parcours audio — 11 novembre 2026

## État courant après l’intégration native

Le chemin rapide est maintenant **Studio de montage → Audio → Sources → Générer avec Google Gemini**. La modale est séparée de la génération Microsoft Edge et ne demande pas de recoller la clé : le runner lit `GEMINI_API_KEY` du processus, puis la variable utilisateur Windows. La langue est détectée depuis le texte; le contrôle de style est en anglais. L’API appelée est Gemini Developer / AI Studio, pas le endpoint Cloud Text-to-Speech de la page de démonstration.

Une synthèse réelle via le runner a déjà été reçue, écoutée et approuvée par l’utilisateur. L’interface native, son envoi réseau, l’écoute dans son lecteur et l’import du résultat dans la timeline n’ont pas encore fait l’objet d’un clic de bout en bout.

Validation de la source courante : les 12 tests Node de `tools/gemini-tts-runner.test.mjs` passent; `cargo check --locked --offline --jobs 1` et le build diagnostique `cargo build --locked --offline --jobs 1 --features gui-diagnostics` passent. Un run ciblé antérieur avait passé 5 tests Rust Gemini; le rerun après recompilation a expiré à 1 800 secondes sans résultat de tests. L’avertissement `unused_mut` dans `src/app/script_ui.rs` est préexistant et hors de ce parcours.

Les captures post-build synthétiques, prises avec le binaire SHA-256 `6eb928098e0e4f75c714ebd2d1a1fb8d33fbf223ec703e8a2333f0a8fbef02a9`, sont [large, 1280 × 820](../../design/native-desktop-mockups/google-gemini-audio-2026-11-11/postbuild-verified-wide/editing-studio-audio.png) (SHA-256 `99a1a3664c4a8e800c7aaa6372519d8c8b5a12ef31247467cfe7cb8a514756de`) et [compacte, 980 × 780](../../design/native-desktop-mockups/google-gemini-audio-2026-11-11/postbuild-verified-compact/editing-studio-audio-compact.png) (SHA-256 `0bb05c4eac2f6b84445b018efb97c65ef09ea10fa2ba786dd97677a313bc64b`). Elles confirment le contenu et la densité de la modale dans une fixture isolée; elles ne valident pas les interactions, la génération par l’interface, le paquet Release ni le projet de l’utilisateur. Le binaire diagnostique n’a pas remplacé la fenêtre ou le raccourci de production.

Les détails source, états, gardes d’insertion et distinctions des services sont dans [la référence UI/UX](../../native/track-content-desktop/docs/interface-ui-ux-reference.md#studio-audio--génération-google-gemini), [la fiche de capture](../../design/native-desktop-mockups/google-gemini-audio-2026-11-11/README.md) et le [skill Google Gemini TTS](../../.agents/skills/google-gemini-tts/SKILL.md).

## Essai connecté ultérieur

L'utilisateur a fourni des captures de la clé et de son projet en niveau Free tier. Le suffixe affiché correspond à la clé stockée dans la variable Windows de l'utilisateur, sans divulgation de la clé complète. Un appel API réel le 11 novembre a généré une phrase synthétique avec `gemini-3.8-flash-tts`, voix Kore : WAV PCM 16 bits, 24 kHz, mono, 3,8 s, `work/gemini-test-audio.wav`, SHA-256 `3609530a1be6b296f6b0868915acafb16a84a6e3979087a55cd6a81cf5490b05`. `ffprobe` confirme son format et sa durée ; aucune écoute ni import Studio n'a été vérifié. La clé a été transmise à ce seul processus depuis la variable utilisateur ; l'héritage par la fenêtre Desktop n'est pas confirmé. Cet essai ne constitue pas une intégration native ni une vérification durable des quotas.

L'utilisateur a ensuite confirmé l'écoute et validé cette voix d'essai. Le runner récupère maintenant, lorsque la variable du processus est absente, la variable utilisateur Windows du même nom. Les 10 tests Node alors exécutés réussissaient; le contrôle local avec la vraie variable et une réponse réseau simulée confirmait la lecture sans affichage du secret. À cette étape historique, la méthode interne d'import n'était pas encore raccordée à l'interface; ce raccordement a été ajouté depuis, comme décrit dans l’état courant ci-dessus.

## Contexte de l'audit initial

Les captures utilisateur montrent la modale Edge TTS, la carte de skill Gemini et la démonstration Cloud. Elles servent de références visuelles ; elles ne prouvent ni une authentification API ni une génération depuis Track Content.

L'API Cloud affichée par « Show request » (`texttospeech.googleapis.com/v1beta1/text:synthesize`) exige une facturation activée. Les voix Gemini n'ont pas de quota gratuit sur cette API. Cette voie ne satisfait donc pas le budget actuel du projet, défini dans `memory/agents/02-budget-automatisation.md`. Aucune facturation n'a été activée et aucun appel de synthèse connecté n'a été lancé pendant cet audit.

L'API Gemini Developer / AI Studio est un autre accès. La tarification officielle consultée ce jour indique un free tier pour Gemini 3.8 Flash TTS. Cette disponibilité publiée ne prouve pas l'accès du compte local ni son niveau de facturation.

## État local vérifié au début de l'audit

- `tools/gemini-tts-runner.mjs` fournit le parcours API et produit un WAV autonome.
- `tools/gemini-tts-demo.mjs` fournit le parcours de démonstration CEF ; ce parcours n'est pas une preuve d'accès API.
- Le catalogue Audio contient déjà `gemini_tts_voice`, avec une consigne agent et les deux parcours.
- Le runner lit la clé uniquement dans `GEMINI_API_KEY`. Cette variable est absente du terminal de cet audit. Aucun autre stockage de secrets ni environnement de processus Desktop n'a été inspecté ; cette observation ne prouve pas l'absence d'une clé sur tout le poste.
- Le `--dry-run` actuel planifie le découpage sans réseau. Il ne valide ni la clé, ni le modèle, ni les quotas, ni la gratuité effective du compte.
- Les tests existants `node --test tools/gemini-tts-runner.test.mjs tools/gemini-tts-demo.test.mjs` passent : 13/13. Les réponses de synthèse y sont simulées.
- Aucune modification d'interface ni reconstruction du logiciel n'avait été réalisée à cette étape de l'audit; la modale et le build diagnostique ont été ajoutés ensuite.

## Contrat visé par l'audit initial, depuis implémenté en partie

Conserver un accès explicite Google dans l'atelier Audio, près de la génération vocale, avec une expérience comparable à Edge : texte, voix, style, essai court, écoute, narration complète, insertion. La carte Skills reste une aide contextuelle ; elle ne suffit pas comme interface quotidienne de configuration et de génération.

1. **Connexion** : afficher « Non configuré », « Configuré, non testé », « Accès vérifié » ou l'erreur précise. Ne jamais déduire « connecté » de la seule présence d'une clé. Une future saisie native doit utiliser un stockage de secrets du système, sans passer par le registre des paramètres de scripts.
2. **Vérification** : distinguer le précontrôle local du test connecté. Confirmer le free tier du projet avant une courte synthèse avec un texte synthétique ; valider le WAV reçu et son écoute. Arrêter si un paiement est requis. Une liste de modèles accessible seule ne prouve pas la capacité de synthèse.
3. **Choix** : proposer les voix effectivement disponibles pour le modèle choisi et la consigne de style. Ne pas transférer aveuglément le catalogue Edge, ses réglages ou le JSON Cloud vers Gemini Developer.
4. **Essai** : conserver un extrait court et sa lecture audio ; toute modification du texte, de la voix, du style ou du modèle invalide l'approbation précédente.
5. **Narration et insertion** : produire le WAV puis utiliser l'import officiel du Studio. Garder l'adaptateur Google séparé de `audio.tts-generate` ; l'absence de repères mot à mot ne doit pas être remplacée par des timecodes inventés. La politique vocale propriétaire reste dans `memory/agents/03-video-capcut-medias.md` et le skill `.agents/skills/google-gemini-tts/SKILL.md`.

Critère de fin : un essai connecté gratuit réellement reçu et écouté, puis un WAV importé et lu dans la composition attendue. Ce critère n'est pas encore satisfait.

## Sources officielles consultées

- [Cloud TTS — démarrage et facturation obligatoire](https://docs.cloud.google.com/text-to-speech/docs/get-started)
- [Cloud TTS — tarifs et absence de quota gratuit Gemini](https://cloud.google.com/text-to-speech/pricing)
- [Gemini Developer — tarifs, Gemini 3.8 Flash TTS](https://aistudio.google.com/docs/pricing#gemini-3.8-flash-tts)
