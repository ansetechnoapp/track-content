# Smoke installé du paquet Desktop r36 — 2 octobre 2026

## Faits observés

- ZIP testé : `native/track-content-desktop/dist-native-20261002-r36/TrackContentDesktop-0.1.0.zip`, 739 005 017 octets, SHA-256 `791C759989D7C7BB31A3E2DAEB0D0CE14E15B464F783C778B0A68AA322983FE1`.
- Le test a lancé `packaging/test-runtime-package.ps1` depuis le dépôt avec `-RenderHyperFrames -KeepFailedProfile`; l’installation et l’exécution se sont faites dans un `LOCALAPPDATA` temporaire, avec l’application sous le dossier utilisateur du profil de test.
- Les reçus de ce profil montrent un rendu HyperFrames terminé avec MP4/WebM et une annulation avec suppression des sorties partielles.
- Le script `test-runtime-package.ps1` ne supprime le profil quand `-KeepFailedProfile` est actif qu’après avoir posé `$testCompleted = $true`. Le processus s’est terminé et le profil a disparu : le parcours complet du smoke a donc atteint son marqueur de réussite, y compris sa désinstallation et son contrôle de conservation des données.
- Le résumé de réussite du script couvre l’installateur par utilisateur, le démarrage GUI et SQLite, la CLI 18/2, 83 scripts, 32 points d’entrée locaux vérifiés par empreinte, la recherche médias, les services et opérations sur fixtures CapCut, Whisper/VAD, le rendu HyperFrames, ainsi que la conservation des données après désinstallation.

## Cause et résolution

- Les correctifs récents d’emballage et du harness Windows étaient présents dans r36. Le smoke installé est passé hors dépôt; aucune correction supplémentaire du paquet n’a été nécessaire pendant cette vérification.

## Prévention

- Conserver le smoke depuis le ZIP extrait, hors dépôt et avec `-KeepFailedProfile` pour préserver les diagnostics en cas d’échec.
- Séparer le statut du paquet de celui de la parité fonctionnelle : cette suite vérifie les flux explicitement inclus et les fixtures, mais ne réalise pas toutes les actions des 18 modules.

## Validation

- La commande a tourné sous le gestionnaire de ressources avec profil `render`, estimation de 6 144 Mio, 2 threads et verrou `heavy-render`.
- Le rendu HyperFrames a produit les reçus MP4/WebM; le second run d’annulation a enregistré `cancelled` et nettoyé les sorties partielles.
- Le profil de test a été supprimé par le chemin de réussite du script, activé par `-KeepFailedProfile` uniquement quand `$testCompleted` est vrai.

## Limites

- L’interface n’a pas été inspectée visuellement dans cette exécution. Les actions métier de tous les modules, les flux sur copies réelles de brouillons CapCut, l’import d’une archive utilisateur réelle et les mesures de performance demandées restent à valider.
- Le relevé de `startedAt`/`completedAt` du gestionnaire n’a pas été conservé dans la sortie consultable; aucune durée totale n’est annoncée.
- Aucun projet CapCut utilisateur n’a été ouvert ou modifié.
