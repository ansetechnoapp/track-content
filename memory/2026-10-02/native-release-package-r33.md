# Paquet Desktop r33 : moteurs autonomes et mesures partielles

## Faits observés et cause confirmée

L’audit r32 a trouvé le moteur Whisper sans ses modèles. La liste des scripts inclus ne prouvait donc pas l’autonomie de Speech/Audacity. Le smoke d’annulation active avait également révélé une transaction HyperFrames laissée sur disque; cette cause a été corrigée et vérifiée dans r32.

## Résolution appliquée

r33 embarque les modèles Whisper/VAD existants, leurs empreintes/provenance et un test de chargement réel. Il conserve les résultats/historiques partagés et les correctifs de baux/descendants/nettoyage HyperFrames. Le test livré est exécuté depuis le paquet, sans prendre ses fixtures dans le dépôt.

## Validation

- ZIP `native/track-content-desktop/dist-native-20261002-r33/TrackContentDesktop-0.1.0.zip` : 738 876 874 octets, SHA-256 `E4115F5F9F54FFA17E63DE3C45D98D36472A97C53DC851A27A70CC3A64600412`.
- 7-Zip : `Everything is Ok`, 47 614 fichiers, 4 298 dossiers, 1 965 559 701 octets décompressés. Manifeste : 85 fichiers critiques et 32 points d’entrée pour 83 scripts.
- Smoke embarqué depuis le ZIP extrait : code 0. Installation/profil temporaire hors dépôt, démarrage natif/SQLite, CLI 18 modules/2 pages, recherche médias, worker CSV et rejeu, dossiers, opérations CapCut sur fixtures synthétiques, exports stickman décodables et désinstallation conservant les données.
- HyperFrames : MP4/WebM/rapport empreintés, décodage, trois processus inscrits sur le bail; annulation pendant le moteur actif avec nettoyage complet. Garde `fetch` : zéro tentative.
- Whisper : test installé 1/1, JSON produit et VAD chargé depuis les modèles copiés; source WAV et modèles inchangés. Pas de transcription de voix réelle testée.
- Tests source : Rust 118 réussis, 0 échec, 1 ignoré; tests HyperFrames/baux/lifecycle 13/13, ESLint ciblé et registre valides. Contrat installateur installation/mise à jour/altération/raccourci/désinstallation testé précédemment dans cette tranche.

Le rapport du runner HyperFrames fournit `startedAt=2026-10-02T15:32:00.491Z`, `completedAt=2026-10-02T15:33:13.175Z`, soit 72 684 ms pour cette plage du rendu. Durée totale inconnue sans les horodatages du gestionnaire de scripts.

Un observateur externe a mesuré l’arbre de processus entre `2026-10-02T15:29:26.4657327Z` et `2026-10-02T15:35:47.9642907Z`, après le début du test : 70 échantillons, intervalle demandé de 5 s, 86 processus vus. Pics échantillonnés : working sets cumulés 1 347 227 648 octets, mémoire privée cumulée 1 354 690 560 octets, CPU 42,46 % de la machine. Ces sommes peuvent compter des pages partagées plusieurs fois; les processus courts peuvent être manqués. Ce ne sont ni les maxima matériels, ni la mesure complète du flux demandé. JSON : `dist-native-20261002-r33/runtime-resource-samples.json`.

L’observateur `packaging/Measure-DesktopProcess.ps1`, ajouté après le staging r33, est validé sous PowerShell 5.1 sur un parent et son enfant : suivi après sortie du parent, mémoire mesurée et refus d’écrasement du rapport. Le test tient compte des descendants `conhost.exe`. Il n’est pas inclus dans r33.

## Prévention et limites

Précontrôler les modèles, bibliothèques et destinations; lancer les tests embarqués depuis le ZIP; ne jamais confondre inventaire/inclusion et parité métier. Les 18 modules restent partiels. Contrôles visuels des écrans, actions GUI approuvées, flux complet jusqu’à CapCut, profil navigateur réel, autre compte Windows, interruption/cache et mesures intégrales restent à terminer. Aucun brouillon, dossier, D1 ou média utilisateur n’a été modifié; `/tools` reste actif.
