# Génération parallèle des quatre profils de voix sur `/tools?tool=voice`

Date : 16 septembre 2026 · Domaine : `/tools` / parcours voix off · Texte vers voix

## Faits observés

- Sur l'étape « Générer la voix » de `/tools?tool=voice`, les quatre profils (`Naturelle`, `Chaleureuse`, `Claire`, `Dynamique`) étaient de simples boutons de pré-sélection : l'utilisateur devait générer une version, changer de profil, regénérer, et chaque nouvelle génération remplaçait l'audio précédent.
- Le lecteur unique affichait une seule narration à la fois ; aucune comparaison côte à côte n'était possible.
- Les curseurs fins (vitesse, hauteur, volume, graves, présence, brillance) reproduisaient l'ancien mode profil unique et n'avaient plus de rôle dans la comparaison des quatre profils.

## Cause confirmée

- L'état client ne contenait qu'un seul `ttsResult` écrasé à chaque génération, et le formulaire n'envoyait qu'un seul jeu de `settings` par appel HTTP vers `/api/speech/tts` du serveur vocal local 8789.

## Résolution appliquée

- Une seule action « Générer et lire tout le texte » lance maintenant `generateAllVoiceProfiles` : le même texte intégral, la même langue et la même voix sont envoyés aux quatre profils en parallèle (`Promise.all` sur les quatre presets), chaque appel garde son propre `batchId` de lot et son `operationId` Redux.
- Chaque version est rendue par `ProfileResultCard` dans une grille de quatre colonnes : lecteur audio distinct, étiquette `PROFIL · <nom>`, statut (`GÉNÉRATION…` / `PRÊTE` / `ÉCHEC`), récapitulatif des réglages du profil, mot synchronisé, audit texte intégral, et téléchargements audio/SRT suffixés par le profil (`-natural`, `-warm`, `-clear`, `-dynamic`).
- L'historique est conservé : les lots sont empilés (nouveaux en premier) et jamais remplacés ; la barre d'action groupée affiche `X/4 versions prêtes · lecteurs indépendants` et propose « Tout écouter en même temps » / « Arrêt groupé » pour comparer.
- Chaque carte expose « Nettoyer cette version » qui charge l'audio du profil choisi dans l'étape de nettoyage existante.
- Le fieldset des curseurs et le bouton « Réinitialiser » ont été retirés du parcours génération : les réglages par profil sont figés dans `TTS_PRESETS`, aucune saisie manuelle ne vient fausser la comparaison.
- Redux conserve uniquement métadonnées et statuts par profil (`proof.profile`) ; audio, lecteurs et refs DOM restent locaux.

## Prévention à conserver

- Toute évolution du parcours voix doit préserver l'historique des lots : ne jamais réintroduire un état unique `ttsResult` qui écrase la version précédente.
- Les noms de fichiers exportés doivent garder le suffixe de profil pour que les quatre MP3 restent distinguables dans CapCut.
- Les contrats `tests/voice-profile-batch-contract.test.mjs` verrouillent la génération parallèle, l'historique, la lecture groupée et la grille de quatre colonnes ; les mettre à jour avant toute refonte du flux.

## Validation réalisée

- Typecheck `tsc --noEmit` : 0 erreur.
- ESLint ciblé sur `app/components/voice-polish-panel.tsx` : 0 erreur.
- Contrats voix : 15/15 (`voice-profile-batch-contract` 5/5, `voice-flow-contract` mis à jour, `speech-automation-contract` mis à jour).
- Test réel navigateur sur `/tools?projectId=projet-a4c49fa0-410d-4836-ad5d-b8a71b35b843&tool=voice&capcutDraftId=941731A5-2A87-4405-8527-DC3B9E489C24` : texte de 58 caractères généré → 4 cartes `PRÊTE`, 4 sources audio distinctes, audits 58 caractères / 9 mots / 9 mots horodatés, barre `4/4 versions prêtes · lecteurs indépendants` et bouton « Tout écouter en même temps » présents.

## Audit senior complémentaire (même jour)

### Faits observés

Audit complet de l'implémentation (composant, serveur vocal 8789, contrats, styles) après la première mise en production du flux parallèle. Quatre anomalies réelles identifiées puis corrigées.

### Anomalies confirmées et corrections

- **B1 · P1 (composant)** : les quatre événements `play` déclenchés par « Tout écouter en même temps » passaient par le handler individuel, qui remettait `groupPlaying` à `false` et écrasait le message groupé — le bouton repassait immédiatement sur « Tout écouter » pendant la lecture des quatre versions. Correction : marqueur `groupPlaybackActiveRef` consulté par `handleCardPlayAudio`.
- **B1bis · P2 (résiduel du B1)** : une version qui démarre lentement (chargement MP3, `readyState` bas) envoyait son `play` après la fin des autres et faisait s'effondrer l'état groupé trop tôt. Correction : évaluation centralisée dans `evaluateGroupState()` — un élément en mise en mémoire tampon (`!ended && !error && readyState < 3`) reste compté comme membre du groupe jusqu'à ce qu'il joue, se termine ou échoue (`groupPlaybackFailuresRef`). `handleGroupElementEnded` et les échecs de `play()` passent tous par cette fonction unique.
- **B2 · P1 latent (composant/serveur)** : le client hachait le texte brut (fins de ligne potentiellement CRLF) alors que le serveur normalise `\r\n → \n` avant ses audits — un texte collé depuis Windows faisait échouer les quatre profils avec « L'audit du texte complet ne correspond pas ». Correction : même normalisation côté client (`ttsText.replace(/\r\n/g, "\n")`) pour le compteur et pour `generateAllVoiceProfiles`. Validé en navigateur avec un texte CRLF réel : 4/4 profils générés.
- **B3 · P2 (composant)** : le bouton groupé s'activait via `ttsReadyCount` (tous lots confondus) mais ne lisait que le lot le plus récent — un historique prêt sans lot courant rendait le bouton inopérant. Correction : activation sur `latestBatchReadyCount`.
- **B4 · P3 (serveur)** : aucun nettoyage des jobs TTS sur disque ; `work/tts/` grossissait indéfiniment. Correction : `cleanupTtsJobs()` purge les dossiers de plus de 24 h (TTL `TRACK_TTS_TTL_MS`), exécutée au démarrage puis toutes les heures (`setInterval` non bloquant). Passé le TTL, « Nettoyer cette version » perd la sync mot par mot, ce que le serveur explique déjà via `syncSkipped` « source introuvable ».
- **Hygiène refs (P3)** : `registerGroupAudio` retenait les éléments détachés comme `null` au lieu de retirer la clé — fuite potentielle sur les lots historiques. Correction : `groupAudioRefs.current.delete(...)` sur détachement.

### Points audités sans anomalie

- Concurrency serveur : `generateTts` spawn 4 processus `edge-tts-word-sync.py` indépendants + FFmpeg — pas de goulot d'événement-boucle (aucun calcul lourd in-process) ; la machine 32 Go absorbe 4 encodages MP3 courts.
- Cohérence audit client/serveur : `buildTtsTextAudit` (compteurs + SHA-256) correspond exactement aux attentes client (sauf CRLF, corrigé ci-dessus).
- Rétention : `narration.txt` et `narration-source.mp3` supprimés après réponse (confidentialité) ; `narration.mp3` + `word-cues.json` + SRT conservés pour le nettoyage et la sync.
- Sécurité des routes fichiers : `ttsJobDirectory` valide le motif `tts-<uuid>` avant construction de chemin — pas de traversal.

### Validation complémentaire

- `node --check tools/speech-removal-server.mjs` : OK. Typecheck + ESLint : 0 erreur. Contrats : 15/15 (nouveaux motifs verrouillés : `groupPlaybackActiveRef`, `handleCardPlayAudio`, normalisation CRLF, `latestBatchReadyCount`, `cleanupTtsJobs`, `TTS_JOB_TTL_MS`).
- Test navigateur final (texte « validation finale de la lecture groupee ap_correctif », 52 caractères) : 4/4 prêtes ; lecture groupée → `playingCount: 4`, bouton « Arrêt groupé » et message groupé conservés pendant la lecture ; arrêt groupé → `allPaused: true`, retour « Tout écouter en même temps », message d'arrêt affiché ; lecture individuelle → 1 seul audio en cours, message mot par mot, bouton groupé intact.
- Serveur vocal 8789 redémarré pour activer `cleanupTtsJobs` ; les 19 jobs existants de moins de 24 h sont conservés.

### Prévention supplémentaire

- Toute évolution du couple client/serveur sur le texte de narration doit conserver la même normalisation CRLF des deux côtés — le contrat de test verrouille les deux motifs.
- La décision « la lecture groupée est-elle terminée ? » doit rester centralisée dans `evaluateGroupState()` ; ne pas réintroduire de second évaluateur qui divergerait.
- Le TTL TTS (24 h par défaut) implique qu'un lot audio de plus d'un jour ne pourra plus être nettoyé avec sa sync mot par mot : si un flux de travail nécessite plus longtemps, augmenter `TRACK_TTS_TTL_MS`.

## Audit CTO et correction de la détection de langue

### Symptôme observé

Le flux parallèle et ses quatre lecteurs étaient présents, mais le résultat de langue/voix choisi par le serveur n'était pas visible sur les cartes. La détection automatique comparait aussi des indices forts multi-mots à un ensemble de mots unitaires : ces indices ne pouvaient donc jamais être reconnus.

### Cause confirmée

`detectTtsLanguage` construisait des chaînes comme `lumiere naturelle` puis les cherchait dans un `Set` contenant uniquement `lumiere` et `naturelle`. Le score reposait ensuite sur des mots fréquents ambigus, avec une confiance trop élevée pour un texte d'un seul mot.

### Résolution

- Extraction de la détection dans `tools/tts-language-detection.mjs`, avec indices partagés pour les six langues proposées.
- Reconnaissance des séquences multi-mots, mots forts pondérés et mots communs bornés ; confiance basse conservée pour les textes trop courts ou ambigus.
- Affichage sur chaque carte de la langue, de la voix réellement sélectionnée et du niveau/source de détection.
- Aucun changement au contrat des quatre profils, à la normalisation CRLF, à la lecture groupée ou à l'historique des lots.

### Validation

- Détection unitaire : 13/13 contrats voix, dont les six langues représentatives et le cas ambigu `Bonjour.`.
- `pnpm typecheck` et ESLint ciblé : 0 erreur.
- Instance HTTP isolée du serveur vocal : quatre POST TTS simultanés, tous `200`, langue `fr`, confiance `high`, voix `male`, 13 mots horodatés par réponse et quatre fichiers audio valides.
