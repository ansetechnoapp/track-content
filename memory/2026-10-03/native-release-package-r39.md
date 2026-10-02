# Track Content Desktop r39 — installation et contrôles

## Livraison observée

- ZIP : `native/track-content-desktop/dist-native-20261002-r39/TrackContentDesktop-0.1.0.zip`.
- Taille : 748 158 167 octets.
- SHA-256 : `6B4272F747B6828E88D808485B99164D44F9FF69D89BF75742FAC185590A6DA9`.
- 7-Zip : code 0, `Everything is Ok`, 47 636 fichiers, 4 301 dossiers, 1 975 185 163 octets décompressés.
- 104 fichiers critiques; 84 scripts enregistrés et leurs 32 points d’entrée vérifiés.
- Installé dans `%LOCALAPPDATA%/Programs/Track Content Desktop` avec le raccourci du menu Démarrer. Les 104 empreintes installées passent une nouvelle vérification.
- Base utilisateur avant/après la mise à jour : SHA-256 identique `B6FBC9BCF70344153E94EF90D156045BD5225FE60CFF04084677A00BF5F4D8D1`. Cette comparaison couvre l’installation, pas toutes les activités simultanées des autres chats.
- Binaire installé : SHA-256 `66F391B329A6CEBE6296A015529D1662FB429D9305031C19A461D3C5AD1D2A93`. La CLI de l’installation utilisateur retourne 18 modules, deux pages et l’action `speech.separate-copy`.
- L’audit SQLite en lecture seule trouve zéro artefact enregistré dans cette base; aucun artefact de cette base ne référence le dossier du programme supprimé pendant la mise à jour.

## Cause et résolution des incidents

Voir `memory/2026-10-02/native-speech-copy-validation.md` pour les défauts du runner Paroles, la conservation des pistes, les budgets enfants, les ressources intégrées absentes et la compilation accidentelle du checkout vivant.

r39 compile un snapshot cohérent figé avant les modifications Sites du chat « Choisir la technologie de contrôle ». Le manifeste Cargo vivant et toutes ses modifications sont préservés. L’assembleur utilise le Cargo.toml/lockfile du staging, les 14 ressources intégrées contrôlées et un verrou exclusif. Kevin a autorisé la coordination de ce chat et de « Nettoyer les fichiers inutiles »; leurs dossiers réservés n’ont pas été supprimés par le chat de migration.

## Validation

Le smoke du dossier de paquet figé, installé dans un profil temporaire hors dépôt, a terminé avec le code 0 : GUI/SQLite, CLI 18/2/84, services, fixtures CapCut, séparation Paroles sur copie, HyperFrames MP4/WebM hors réseau et annulation active, chargement Whisper/VAD CPU, désinstallation avec conservation des données. Le contrat d’installation dédié passe aussi : raccourci, mise à jour, rejet de paquet modifié et conservation des données.

Le second smoke, lancé depuis le ZIP lui-même, a aussi terminé avec le code 0. Installation/GUI/CLI, exports de références, fixtures et séparation Paroles, rendu HyperFrames et annulation, chargement Whisper/VAD, désinstallation et nettoyage ont passé. Whisper a attendu son admission jusqu’à ce que la disponibilité remonte; aucune réserve ou estimation n’a été diminuée.

La preuve Paroles du second passage est conservée hors du profil temporaire : `dist-native-20261002-r39/speech-separation-zip-validation.json`. Elle vérifie la demande altérée refusée, la source inchangée, les pistes originales de la copie préservées, les IDs uniques, les miroirs synchronisés et l’absence de remplacement de liaison par le runner. Le reçu déclare 12 nouvelles pistes et `guiApprovalTested: false`.

La version installée a été lancée pour Kevin après le smoke, depuis son dossier dans Programs et sans commande Cargo/pnpm ni serveur web. Ce démarrage ne constitue pas une validation humaine des actions métier de ses écrans.

Les journaux et preuves d’installation se trouvent dans ce même dossier r39 : `runtime-zip-smoke.log`, `user-installation-validation.json`, `installed-integrity-validation.json`. Le relevé `runtime-smoke-resources.json` couvre une partie du premier smoke seulement, de `2026-10-02T22:31:08.367465Z` à `22:36:52.0415211Z`; les limites et les pics échantillonnés sont consignés dans le rapport Paroles précédent. Aucune durée totale GUI ou amélioration comparée n’est annoncée.

## Prévention et travail restant

Les gardes RAM/CPU et les formats CapCut connus restent appliqués. Un manque de mémoire attend une admission; il ne déclenche pas une réduction arbitraire de la réserve. Conserver les reçus avant le nettoyage automatique des profils de test.

La migration intégrale reste ouverte : export WebM Motion, validation des actions/erreurs/reprises GUI des 18 modules, import d’une archive utilisateur réelle, copie réelle CapCut et compte Windows distinct. Aucun export navigateur portant le nom standard de l’application n’a été trouvé dans Downloads ou Desktop lors de la recherche ciblée. Cela ne prouve pas qu’il n’existe pas ailleurs. Aucun brouillon CapCut utilisateur n’a été modifié. `/tools` reste actif.
