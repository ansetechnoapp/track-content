# Accès Google TTS et simplicité du parcours audio — 11 novembre 2026

## Résultat de l'audit

Les captures utilisateur montrent la modale Edge TTS, la carte de skill Gemini et la démonstration Cloud. Elles servent de références visuelles ; elles ne prouvent ni une authentification API ni une génération depuis Track Content.

L'API Cloud affichée par « Show request » (`texttospeech.googleapis.com/v1beta1/text:synthesize`) exige une facturation activée. Les voix Gemini n'ont pas de quota gratuit sur cette API. Cette voie ne satisfait donc pas le budget actuel du projet, défini dans `memory/agents/02-budget-automatisation.md`. Aucune facturation n'a été activée et aucun appel de synthèse connecté n'a été lancé pendant cet audit.

L'API Gemini Developer / AI Studio est un autre accès. La tarification officielle consultée ce jour indique un free tier pour Gemini 3.8 Flash TTS. Cette disponibilité publiée ne prouve pas l'accès du compte local ni son niveau de facturation.

## État local vérifié

- `tools/gemini-tts-runner.mjs` fournit le parcours API et produit un WAV autonome.
- `tools/gemini-tts-demo.mjs` fournit le parcours de démonstration CEF ; ce parcours n'est pas une preuve d'accès API.
- Le catalogue Audio contient déjà `gemini_tts_voice`, avec une consigne agent et les deux parcours.
- Le runner lit la clé uniquement dans `GEMINI_API_KEY`. Cette variable est absente du terminal de cet audit. Aucun autre stockage de secrets ni environnement de processus Desktop n'a été inspecté ; cette observation ne prouve pas l'absence d'une clé sur tout le poste.
- Le `--dry-run` actuel planifie le découpage sans réseau. Il ne valide ni la clé, ni le modèle, ni les quotas, ni la gratuité effective du compte.
- Les tests existants `node --test tools/gemini-tts-runner.test.mjs tools/gemini-tts-demo.test.mjs` passent : 13/13. Les réponses de synthèse y sont simulées.
- Aucune modification d'interface ni reconstruction du logiciel n'a été réalisée dans cet audit.

## Parcours recommandé, à implémenter après qualification de l'accès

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
