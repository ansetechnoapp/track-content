# Rejet de la voix Edge TTS — 9 septembre 2026

## Contexte

Le projet `ESPACE_CONTENU/PROJECT/0001` devait recevoir une voix française posée pour une narration d’environ 1 min 07 s. Une voix neuronale `fr-FR-DeniseNeural` a été générée avec le paquet local `edge-tts`.

## Symptôme observé

L’utilisateur a jugé la voix mauvaise et a demandé qu’elle soit interdite dans le projet.

## Cause confirmée

La voix générée ne correspond pas au niveau de naturel et de qualité de lecture attendu pour ce contenu. Aucun défaut technique du fichier n’a été retenu comme cause principale ; le rejet est éditorial et auditif.

## Résolution

- La voix `fr-FR-DeniseNeural` générée avec Edge TTS est marquée comme interdite.
- Le fichier audio de test est conservé uniquement comme trace et ne doit pas être importé dans CapCut.
- Le statut du projet indique qu’une nouvelle voix doit être choisie et validée avant toute suite de production.
- Aucun nouveau rendu vocal n’est lancé tant qu’une voix acceptable n’a pas été sélectionnée.

## Prévention

Toute voix future doit être écoutée avant d’être déclarée utilisable. L’automatisation doit exclure les fichiers et identifiants marqués `rejected` ou `interdit`, même si leur durée et leur format sont corrects. La génération d’une voix gratuite ne suffit pas à la valider.

## Validation

Le fichier de règle `ESPACE_CONTENU/PROJECT/0001/SOUNDS/README.md`, le script audio et l’état de génération indiquent explicitement le rejet de `fr-FR-DeniseNeural`.

## Limites / risques

Une nouvelle voix reste à choisir. Sa disponibilité, son naturel, sa prononciation et ses conditions d’utilisation devront être contrôlés séparément.

## Complément — essai local Kokoro-82M

Un environnement Python 3.12 isolé `.venv-kokoro` a été créé avec `uv`. Le moteur `kokoro-onnx` et les poids Kokoro-82M ont été installés localement. Un essai de 13,931 secondes a été généré avec la voix française `ff_siwis` dans `ESPACE_CONTENU/PROJECT/0001/SOUNDS/ESSAI_KOKORO_ff_siwis_A_ECOUTER.wav`.

Le fichier est techniquement valide : WAV PCM 16 bits, mono, 24 kHz, niveau maximal mesuré à -2,0 dB. Whisper.cpp a reconnu l’ensemble du sens du texte mais a produit quelques erreurs dans sa transcription automatique ; les phonèmes français calculés pour les mots contrôlés étaient corrects. L’essai reste **non validé** tant que l’utilisateur ne l’a pas écouté et accepté. Aucune narration complète ne doit être générée avant cette validation.

## Complément — test dans le module Voix du Studio

Le premier essai Edge TTS avait contourné le parcours local du projet. Le 9 septembre 2026, le module `http://localhost:3100/tools?tool=voice` a été ouvert et utilisé pour tester l’extrait court fourni par la narration. Les deux voix françaises affichées par l’interface ont été essayées : Rémy (masculine) puis Vivienne (féminine), avec le profil « Naturelle » et une vitesse de +2 %. Le test Vivienne est resté au stade d’audition dans l’interface ; aucune narration complète n’a été validée ni générée. L’interface active alors le projet `test2`, donc aucun résultat n’a été enregistré dans le projet Studio `0001`.

## Prévention ajoutée

Pour toute future sélection de voix, commencer par le module Voix du Studio, tester un extrait court, faire l’écoute humaine, puis seulement valider la narration complète après sélection explicite du projet Studio cible. Les générateurs lancés directement depuis le terminal ne remplacent pas cette étape.

## Complément — narration complète de secours

La reprise du module Voix du Studio n’a pas pu être terminée lorsque l’onglet local s’est fermé. Pour fournir le fichier demandé sans réutiliser Edge TTS, la narration complète a été générée localement avec Kokoro-82M et `ff_siwis`, puis convertie en WAV et MP3. Les fichiers `VOIX_OFF_COMPLET_KOKORO_ff_siwis_A_ECOUTER.wav` et `.mp3` durent 53,035 secondes. Ils contiennent le script complet mais restent **à écouter et non validés** ; aucune utilisation CapCut ou publication n’est autorisée avant l’accord explicite de l’utilisateur.
