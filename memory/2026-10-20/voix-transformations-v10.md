# Préférence v8 et transformations v10

L'utilisateur préfère explicitement `audio-1-v8-comparaison-v9.mp3` à l'essai storyteller v9, puis demande de modifier fortement la voix en évitant un rendu robotique. La préférence auditive utilisateur prime sur les rapprochements spectraux avec la référence ; ne pas revenir au profil feutré v9 par défaut.

Deux essais sont calculés depuis ce MP3 précis : v10 grave (-3 demi-tons) et v10 claire (+3 demi-tons), avec une seule passe Praat/PSOLA, facteurs de formants et de variation de hauteur à 1, durée conservée, égalisation légère et gain constant pour comparaison de niveau. Pas de nouveau nettoyage neuronal, gate, compression, coupe ou changement de vitesse.

La v6 antérieure utilisait également Praat mais modifiait les formants et suivait une nouvelle passe neuronale ; la cause du rendu robotique n'avait pas été isolée. Ici les formants sont conservés et le nettoyage supplémentaire est omis. Cela ne prouve pas l'absence d'artefacts. Le filtre Rubber Band a été vérifié mais n'est pas disponible dans le FFmpeg installé ; aucun moteur ni service ajouté.

Contrôles : durée de transformation 52,773 s, amplitudes finies, médiane de hauteur initiale 121,77 Hz puis 102,82 Hz (grave, -2,93 demi-tons mesurés) et 145,13 Hz (claire, +3,04). Les MP3 sont entièrement décodés pour contrôler niveau et crêtes ; rapports sous `work/voice-review-2026-10-20/voice-v10-report.json` et `voice-v10-transform.json`. Sorties WAV24/48 kHz et MP3 192 kbit/s. Les deux propositions restent à valider à l'écoute de l'utilisateur ; aucune écoute perceptive par l'agent.

Les scripts sont ponctuels dans le dossier de la revue, exécutés via l'ordonnanceur partagé (un thread, mémoire estimée 1024 Mio, verrou de revue). Aucun nouvel écran ni projet de production créé.
