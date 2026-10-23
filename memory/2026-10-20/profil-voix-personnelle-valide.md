# Profil de voix personnelle validé — 20 octobre 2026

## Faits et décision utilisateur

Deux enregistrements WhatsApp sont fournis pour tester le nettoyage et l'enrichissement de la voix réelle. Les itérations se concentrent ensuite sur le premier fichier (66,347 s). La v6 avec Praat et une passe neuronale supplémentaire est rejetée comme trop robotique ; la contribution respective des traitements n'est pas isolée. Retour à la v5 appréciée, coupe supplémentaire des pauses en v7, nettoyage résiduel et accélération légère en v8. L'utilisateur valide la v8 : « c'est déjà bon », puis demande la liste détaillée des réglages à automatiser.

## Résultat et autorité des paramètres

- [Recette détaillée validée](../../work/voice-review-2026-10-20/profil-voix-valide-v8.md).
- [Profil structuré et empreinte du WAV de référence](../../work/voice-review-2026-10-20/profil-voix-valide-v8.json).
- [Audio MP3 validé](../../work/voice-review-2026-10-20/audio-1-naturel-v8-nettoye.mp3).

Ces fichiers portent les paramètres exacts ; ne pas les recopier dans une règle permanente. La recette comprend plusieurs étapes intermédiaires dont les niveaux comptent. Ne pas la réduire à la seule dernière passe de nettoyage et de vitesse. Le chemin validé exclut la v6 rejetée.

## Validation et limites

Le MP3 est décodé intégralement : durée 52,773 s, niveau -19,28 LUFS mono, crête vraie -1,83 dBTP. L'utilisateur juge le résultat satisfaisant ; aucune écoute perceptive de l'agent n'est attestée. Le profil est personnel et validé sur ce fichier ; seuils de bruit, niveaux et pauses doivent être remesurés pour les nouvelles prises. Il n'existe pas encore de nouveau moteur générique ni d'écran créé par cette demande.

## Prévention issue des essais

Le réglage qui sonnait robotique ne doit pas devenir le défaut. Une mesure de silence très faible ne certifie pas un timbre naturel. Les retours utilisateur restent la preuve perceptive disponible. Les noms v7/v8 « naturel » désignent le chemin apprécié, qui garde les petites modifications de hauteur antérieures ; ils ne signifient pas un retour intégral au fichier brut.
