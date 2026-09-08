# Appariement voix / langue du 8 septembre 2026

## Contexte

Le module « Voix off » devait accepter un texte collé, essayer les voix disponibles et choisir une voix adaptée à la langue du texte. La capture utilisateur montrait Arbor et Sol dans les réglages vocaux de ChatGPT.

## Symptôme observé

Arbor et Sol ne figurent pas dans le catalogue du moteur TTS utilisé par le site. Le premier contrôle de disponibilité signalait aussi à tort le moteur comme indisponible.

L’interface générait auparavant toute la narration avant de permettre l’écoute ; elle ne proposait pas de test court ni de validation explicite de la voix choisie.

## Cause confirmée

Arbor et Sol sont des voix internes à ChatGPT et ne sont pas exportées vers le moteur TTS du site. Le catalogue Edge TTS disponible sur la machine fournit des voix natives distinctes par locale. L’import Python d’`edge_tts` dépasse parfois cinq secondes à froid ; la sonde existante, limitée à cinq secondes, expirait avant de confirmer l’installation.

## Résolution

- Conservation du couple français Rémy / Vivienne, confirmé comme le meilleur choix pour un texte français.
- Ajout de paires natives pour l’anglais, l’espagnol, l’italien, l’allemand et le portugais.
- Ajout d’une détection automatique par indices lexicaux, d’un choix manuel de langue et d’un avertissement lorsque la confiance est faible.
- Ajout du résultat de langue et de la voix réellement choisie dans la réponse et l’aperçu audio.
- Sonde TTS portée à 30 secondes et mise en cache pendant la session du serveur.
- Ajout de quatre profils rapides (`Naturelle`, `Chaleureuse`, `Claire`, `Dynamique`) et de six réglages fins : vitesse de -30 à +30 %, hauteur de -40 à +40 Hz, volume de -20 à +20 %, graves à 120 Hz, présence à 3 kHz et brillance à 8 kHz de -6 à +6 dB.
- Les réglages de vitesse, hauteur et volume sont transmis à la synthèse ; les trois bandes de fréquences sont réellement appliquées par FFmpeg avec un limiteur de sécurité. Le serveur refuse les valeurs hors plage au lieu de les accepter silencieusement.
- Refonte du parcours d’interface : choix initial exclusif entre générer et importer, un seul formulaire visible à la fois, puis passage explicite de la voix générée vers l’étape de nettoyage avant le rendu final.
- Ajout d’un test vocal court fondé sur la première phrase utile du texte, avec lecteur dédié, texte testé et réglages affichés dans l’interface.
- La génération complète reste désactivée jusqu’au démarrage de la lecture ; tout changement de texte, langue, voix, profil ou réglage invalide l’écoute précédente et exige un nouveau test.
- Audit senior automatisé du parcours : correction des états conditionnels, conservation des réglages avancés, transfert de la narration générée vers un fichier local pour le nettoyage, et ajout d’un contrat de régression dédié.

## Prévention

Toujours faire correspondre la locale de la voix à la langue du texte, conserver le choix manuel pour les textes courts ou mélangés, et ne jamais présenter Arbor ou Sol comme disponibles sur le site sans une source d’export officielle. Le son du test doit reprendre exactement la voix et les réglages de la future narration ; toute modification de ces entrées doit réinitialiser sa validation.

## Validation

Des générations réelles ont réussi pour les six langues en automatique, avec confiance élevée sur les textes d’essai. Les réponses MP3 ont été contrôlées en `audio/mpeg` avec un statut HTTP 200. Un essai Rémy avec vitesse -8 %, hauteur -6 Hz, volume +3 %, graves +2 dB, présence +1 dB et brillance -1 dB a produit un MP3 valide de 39 261 octets et a retourné exactement les réglages appliqués. La nouvelle interface passe `pnpm typecheck`, le lint ciblé, le contrat `tests/speech-automation-contract.test.mjs`, les tests purs de bornage/égalisation et `pnpm build`.

Le parcours d’aperçu a été validé dans le navigateur local : test français Rémy généré, lecteur et mention `LECTURE REQUISE` visibles, passage à `ÉCOUTÉE ✓` au démarrage de la lecture, activation du bouton final, puis réinitialisation correcte après sélection de Vivienne. Le build de production et la suite complète de 187 tests passent, ainsi que le typage, le lint ciblé et `git diff --check`. Les deux contrats dédiés au parcours voix passent également ; aucune erreur reproductible ne reste à corriger.

## Limites / risques

La détection automatique est volontairement légère et couvre les six langues proposées ; pour une langue non proposée ou un texte très court, choisir manuellement la langue. Les voix Arbor et Sol ne sont pas disponibles via ce moteur. La synthèse reste dépendante de l’environnement TTS configuré sur la machine.
