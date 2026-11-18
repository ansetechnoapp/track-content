# Validation du paquet Windows Desktop 0.1.0

**Mise à jour du 18 novembre 2026 :** les runners et tests Compilation cités dans les validations r40/r39 ci-dessous appartiennent à ces paquets historiques. Le code et les fichiers de paquet courants ont été retirés avec l’écran **Compilation rapide**.
**Mise à jour du 18 novembre 2026 (quiz) :** les validations ci-dessous lancent `tool quiz-video` et les scripts `quiz-video.*` retirés depuis. Le test du paquet courant ne les contrôle plus ; le quiz se conçoit et se rend uniquement depuis le Studio de montage.

Validations Release réalisées les 1, 2 et 3 octobre 2026. r40 est le snapshot assemblé le plus récent; r39 reste installé dans le profil utilisateur. `/tools` reste la surface active pendant que la parité métier se complète.

## Snapshot r40 — Sites et médias intégrés

- ZIP : `dist-native-20261003-sites-r40/TrackContentDesktop-0.1.0.zip`, 1 260 679 614 octets, SHA-256 `F2AC72A5C296BBA994F41E794D010B743C9790F5C7522808846BB95CB27A0613`.
- 7-Zip : code 0, `Everything is Ok`, 50 065 fichiers, 4 715 dossiers, 3 778 481 182 octets décompressés. Les 106 empreintes critiques du manifeste correspondent au paquet.
- La suite Rust passe : 132 réussis, 0 échec, 1 test D1 local ignoré. `rustfmt`, `node --check` du superviseur et `git diff --check` passent.
- `test-runtime-package.ps1` passe avec code 0 depuis le ZIP extrait, installé dans un profil temporaire puis désinstallé en conservant les données : démarrage GUI/SQLite, CLI 18 modules/2 pages/84 scripts/32 entrées vérifiées, APIs médias et précontrôle texte dynamique, services HyperFrames, Paroles, Compilation, légendes, projets Dossier, Comparaison, CapCut synthétique, stickman, FFmpeg et chargement Whisper/VAD hors dépôt.
- La CLI empaquetée confirme le catalogue ordonné Meta AI → Google Flow → Google Vids → Pexels → Pixabay, les 18 modules historiques, l’absence d’extension requise et `sites open` en attente de la GUI. `sites runtime` détecte WebView2 154.0.4258.53 sans téléchargement automatique. Une instance r40 isolée a démarré la vue avec un profil vide sur la page publique Meta AI; WebView2 a créé ses processus et son profil sans connexion ni génération. La page n’a pas été inspectée visuellement.
- Les adaptateurs médias Pexels/Pixabay sont disponibles avec une clé API enregistrée; aucune clé utilisateur ni requête réelle aux APIs n’a été utilisée dans ce smoke. Les actions Meta AI/Flow/Vids restent désactivées : aucun compte connecté ni génération réelle n’a été testé. Le smoke n’ouvre pas visuellement l’écran Sites et aucune fixture locale de page WebView n’a été utilisée.
- r40 est conservé comme paquet de validation séparé; l’installation utilisateur et sa base r39 n’ont pas été remplacées.

## Snapshot r39

- ZIP : `dist-native-20261002-r39/TrackContentDesktop-0.1.0.zip`, 748 158 167 octets, SHA-256 `6B4272F747B6828E88D808485B99164D44F9FF69D89BF75742FAC185590A6DA9`.
- 7-Zip : code 0, 47 636 fichiers, 4 301 dossiers, `Everything is Ok`.
- 104 empreintes critiques vérifiées dans le paquet et dans l’installation utilisateur; CLI 18 modules/deux pages/84 scripts, 32 points d’entrée agents.
- Installation utilisateur terminée; la base garde le SHA-256 `B6FBC9BCF70344153E94EF90D156045BD5225FE60CFF04084677A00BF5F4D8D1` avant/après cette mise à jour.
- Smoke du dossier figé : code 0, GUI/SQLite hors dépôt, fixtures CapCut dont séparation Paroles sur copie, HyperFrames MP4/WebM hors réseau et annulation active, Whisper/VAD CPU, désinstallation conservant les données.
- Second smoke depuis le ZIP : code 0; Paroles, HyperFrames rendu/annulation et Whisper/VAD passent aussi, puis désinstallation conservant les données et nettoyage du profil. Les gardes RAM/CPU restent appliquées.
- Preuves et limites : `memory/2026-10-03/native-release-package-r39.md` et journaux hors ZIP dans le dossier r39. Les actions GUI métier, l’archive navigateur réelle et le compte Windows distinct restent à valider.

Mise à jour source Paroles : Rust 122/0/1, Node 12/12 et Python 22/22; le harness sur installations isolées confirme la séparation avec source et pistes originales de la copie préservées, empreintes et refus de demande modifiée. r38 n’a pas produit de ZIP : une modification concurrente du manifeste Cargo vivant a été refusée par `--locked`. L’assembleur compile désormais les sources du staging et accepte `-SourceRoot`; r39 reprend le snapshot cohérent conservé avant ces modifications. Voir `memory/2026-10-02/native-speech-copy-validation.md`.

## Snapshot historique r9

- Archive : `dist-native-20261001-r9/TrackContentDesktop-0.1.0.zip`, 680 682 307 octets; SHA-256 `6CDE03FD8CC0FF44D3AFDD7043EABDCADE06347CD83575EBCAD5D9D949AF18F4`.
- `7z.exe t -tzip -mmt=2` : `Everything is Ok`, 47 588 fichiers, 4 295 dossiers et 1 902 178 879 octets décompressés.
- Le manifeste version 1 vérifie 20 fichiers critiques. Le lanceur fait 23 901 184 octets (SHA-256 `44A0AD237D99CDF297699F2F881F58683C2DF68A898202472841F16723F5EB79`), identique au binaire Release.
- `test-runtime-package.ps1` : code 0 dans un `LOCALAPPDATA` temporaire; installation et démarrage GUI/base SQLite hors dépôt, CLI 18 modules/2 pages/79 scripts, synchronisation vocale CapCut allowlistée, création/reprise Dossiers sur fixture, aperçu Dossiers, plan CapCut, services natifs embarqués, MP4 stickman décodé par FFmpeg, HyperFrames prêt/hors réseau et désinstallation avec données conservées.
- `test-installers.ps1` : code 0; raccourci, installation, rejet d’un paquet altéré, mise à jour et désinstallation préservent les données.
- `cargo test --locked` : 98 réussis, 0 échec, 1 ignoré; le test Windows waveOut utilise un WAV synthétique muet pour la lecture, pause, volume par lecteur, déplacement, reprise et arrêt. Aucun son audible n’est envoyé.
- `test-package-build-lock.ps1` : code 0; une deuxième construction vers le même `OutputRoot` est refusée avant compilation.
- La tranche source incluse ajoute le suivi des octets/fichiers, l’annulation de l’import Dossiers et sa reprise idempotente. Le test Rust vérifie le nettoyage du fichier `.pending` et l’immuabilité de la source; le smoke installé ne lance pas l’annulation depuis la GUI.

La fenêtre n’a pas été inspectée visuellement. La parité métier des 18 modules, le profil navigateur réel, le rendu HyperFrames complet, une écoute avec son audible et toutes les actions CapCut/Audacity sur copie restent à valider; `/tools` ne doit pas devenir consultable seulement.

## Snapshot historique r8

- Archive : `dist-native-20261001-r8/TrackContentDesktop-0.1.0.zip`, 680 667 356 octets; SHA-256 `4FCCD0E773168EA567928C94312BDABE847C1CD3158D45F72E83B43DEC636DBA`.
- `7z.exe t -tzip` : `Everything is Ok`, 47 587 fichiers, 4 295 dossiers et 1 902 139 012 octets décompressés.
- `desktop-package.json` contrôle 20 empreintes SHA-256 critiques; le lanceur fait 23 903 744 octets. Le paquet inclut le service natif et le schéma de synchronisation vocale CapCut.
- `test-runtime-package.ps1` : code 0, installation par utilisateur dans un `LOCALAPPDATA` temporaire, démarrage GUI hors dépôt et base SQLite créée, CLI 18 modules/2 pages/79 scripts, commandes voix CapCut allowlistées, création/reprise Dossiers sur fixture CapCut, précontrôle CapCut, FFmpeg stickman 3/9 et décodage MP4, précontrôle HyperFrames hors réseau, désinstallation avec données conservées.
- `test-project-dossier-create.ps1` : code 0 sur fixture isolée; runner/CLI/SQLite créent et reprennent le projet et son dossier. Aucun projet CapCut utilisateur n’a été ouvert ou modifié.
- `test-installers.ps1` : code 0; installation, raccourci, rejet d’un paquet altéré, mise à jour et désinstallation préservent les données du profil de test.
- L’archive d’abord produite pendant deux assemblages concurrents a échoué au contrôle CRC; l’archive r8 livrable a été reconstruite à partir du dossier de paquet intact, puis vérifiée avec 7-Zip et SHA-256 ci-dessus.

Le test de packaging valide l’installation et les parcours explicitement listés; il n’inspecte pas visuellement la fenêtre et ne valide pas encore les 18 modules métier en parité complète, l’archive d’un vrai profil navigateur, un rendu HyperFrames complet, une écoute audio réelle ni toutes les opérations sur copies CapCut/Audacity.

## Snapshot d’archive r7

- Archive : `dist-native-20261001-r7/TrackContentDesktop-0.1.0.zip`, 680 627 779 octets; SHA-256 `35A623F80F8BEB16321F04947610941D45367032E35ED9B7F4046FC4DF2A68EF`.
- `7z.exe t -tzip -mmt=2` : `Everything is Ok`, 47 584 fichiers, 4 295 dossiers et 1 901 988 750 octets décompressés.
- Les 18 empreintes SHA-256 de `desktop-package.json` correspondent toutes au snapshot r6. Le manifeste, le lanceur (23 815 680 octets) et les fichiers runtime critiques n’ont pas changé; r7 met à jour la documentation embarquée.
- Le smoke complet du snapshot r6 au profil temporaire a démarré la GUI et créé la base SQLite, vérifié le CLI (18 modules/2 pages/77 scripts), les fixtures Dossiers/CapCut, l’export stickman avec FFmpeg, HyperFrames hors réseau et la conservation des données à la désinstallation. Le test distinct d’installateur valide raccourci, altération, mise à jour et désinstallation.

Le snapshot r7 a aussi passé `test-runtime-package.ps1` avec code 0 : installation par utilisateur, démarrage GUI et base, CLI 18 modules/2 pages/77 scripts, fixtures CapCut/Dossiers, MP4 stickman décodé, HyperFrames hors réseau et désinstallation conservant les données. La GUI n’a pas été inspectée visuellement et les 18 parcours métier complets restent à valider.

## Snapshot courant r6

- Archive : `dist-native-20261001-r6/TrackContentDesktop-0.1.0.zip`, 680 615 908 octets; SHA-256 `F966F6CED04CF7376A158C6DD4C0BF6C15A1450A8AE994194A1E6484DA889C43`.
- `7z.exe t -tzip -mmt=2` : `Everything is Ok`, 47 583 fichiers, 4 295 dossiers et 1 901 946 807 octets décompressés.
- Lanceur : 23 815 680 octets, SHA-256 `A2623F2CA55910098696EF34651C593ECE1E6E94CB9611A4739D0FB0DFA85ABB`; le manifeste contrôle 18 fichiers critiques.
- `test-runtime-package.ps1` : code 0, profil `LOCALAPPDATA` temporaire, GUI démarrée depuis un répertoire extérieur au dépôt, base SQLite créée, CLI 18 modules/2 pages stickman/77 scripts, fixtures Dossiers et CapCut, décodage FFmpeg du MP4 stickman, précontrôle HyperFrames hors réseau et désinstallation conservant les données.
- `test-installers.ps1` : code 0; raccourci, installation, refus du paquet altéré, mise à jour et désinstallation sans perte des données.

Ce smoke test valide l’installation et quelques parcours de lecture/fixture; il n’inspecte pas visuellement la fenêtre et ne valide ni la parité métier des 18 outils, ni le profil navigateur réel, ni le rendu complet HyperFrames, ni une copie CapCut/Audacity réelle. `/tools` reste actif.

## Paquet vérifié

- Archive : `TrackContentDesktop-0.1.0.zip`, 680 482 094 octets; SHA-256 `1F99ACE930E2B6742D27A69AF6A628DBE6D7B3741F9700BAD22F45F98C1052A7`.
- `7z.exe t -tzip -mmt=2` : `Everything is Ok`, 47 581 fichiers, 4 295 dossiers, 1 901 493 312 octets décompressés.
- Lanceur empaqueté : 23 468 032 octets, SHA-256 `853594BF35C8DEB95CFB57694B5BAE07548355A2F056D8BBDCB95149342CE9BB`; identique au binaire `target/release` utilisé par l’assembleur.
- Le manifeste version 1 et les empreintes des fichiers critiques sont calculés pendant l’assemblage. Le runtime embarque Node, Bun, FFmpeg/FFprobe, Python/VTracer/Pillow et HyperFrames/Chromium headless pour les scripts concernés.

## Tests exécutés

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 90 réussis, 0 échec, 1 ignoré.
- Test Release ciblé `imports_real_project_production_to_a_temporary_desktop_copy_when_configured`, avec `TRACK_CONTENT_TEST_PROJECT_SOURCE=project` : 1 réussi en 283,17 s, 90 filtrés. Il importe les 7 dossiers-projets, plus de 2 Gio de livrables et les exécutions historiques dans une copie temporaire; il vérifie le rejeu idempotent.
- `pnpm run scripts:doctor` : 76 scripts agents, 5 raccourcis et 60 commandes pnpm valides.
- `test-runtime-package.ps1` a terminé avec code 0 dans un `LOCALAPPDATA` temporaire : installation par utilisateur, démarrage de la GUI et création de `track-content.db`, CLI depuis l’extérieur du dépôt (18 modules, 2 pages stickman, 76 scripts), aperçu agent Dossiers en lecture seule, plan CapCut sur fixture synthétique, services CapCut embarqués, export MP4 stickman décodé par FFmpeg, précontrôle HyperFrames prêt et `hyperframes check` sans réseau, désinstallation avec conservation des données.
- `git diff --check` sur les fichiers de cette tranche et les documents de paquet : code 0; seuls les avertissements de normalisation LF/CRLF de Git apparaissent.

## Assemblage

`Build-DesktopPackage.ps1` a terminé intégralement sur les sources actuelles. Il résout Cargo avec `rustup which cargo`, écrit stdout/stderr dans le staging et construit l’archive avec `tar.exe`. Deux autres tâches de packaging ont utilisé le même cache Cargo et volume pendant l’assemblage; le verrou Cargo a sérialisé les compilations. Aucune d’elles n’a été interrompue.

Le smoke r8 a ensuite révélé une collision distincte : deux assemblages visant le même `OutputRoot` pouvaient écrire concurremment avec `tar.exe`, et le premier ZIP a échoué au contrôle CRC. `Build-DesktopPackage.ps1` prend maintenant `.desktop-package-build.lock` en exclusivité dans le dossier de sortie. `test-package-build-lock.ps1` confirme que la seconde invocation est refusée avant compilation. L’archive courante r8 a été reconstruite depuis le dossier paquet testé; `7z t` s’est terminé avec code 0. Taille 680 667 356 octets; SHA-256 `4FCCD0E773168EA567928C94312BDABE847C1CD3158D45F72E83B43DEC636DBA`. Le smoke installé r8 confirme 18 modules, 2 pages stickman et 79 scripts. `test-installers.ps1` termine également avec code 0 pour raccourci, installation, rejet d’un paquet altéré, mise à jour et désinstallation en préservant les données.

Un paquet précédent avait été repris manuellement depuis un staging après la compilation. Le paquet référencé dans ce document est un nouvel assemblage complet, avec le correctif Cargo du script exécuté de bout en bout; le paquet snapshot antérieur et ses empreintes restent décrits dans `memory/2026-10-01/native-audio-preview-package-snapshot.md`.

## Limites restantes

Le smoke test utilise le compte Windows courant avec un `LOCALAPPDATA` temporaire et `-SkipShortcut`; il démarre le processus GUI et vérifie sa base, mais n’inspecte pas visuellement la fenêtre egui. Il ne valide pas un autre compte Windows, un profil navigateur réel, un rendu HyperFrames complet, un projet Audacity réel, l’écoute waveOut avec un son audible, un flux CapCut sur brouillon réel ni toutes les actions métier des 18 modules. La parité totale n’est pas validée; `/tools` reste actif et ne doit pas devenir consultable seulement.

## Snapshot r14 — résultats GUI/CLI

Le 2 octobre 2026, le staging Release contenant les commandes communes d’artefacts a été repris après que l’assembleur eut cessé de montrer une activité à la suite de Cargo. Les 29 fichiers critiques du manifeste ont été hachés et le scan de points de réanalyse a terminé sans lien en 5,7 s. L’archive locale `dist-native-20261002-r14/TrackContentDesktop-0.1.0.zip` pèse 681 190 028 octets (SHA-256 `AD49F2A73BBFD23A53BD0BA1502EBA8181A660AEF1621D524DA0C149EB86AAD7`). 7-Zip signale `Everything is Ok` : 47 600 fichiers, 4 296 dossiers et 1 904 333 420 octets décompressés.

`test-runtime-package.ps1` a installé le staging dans un `LOCALAPPDATA` temporaire, lancé la GUI et la base hors dépôt, contrôlé la CLI (18 outils, 2 pages stickman, 81 scripts), effectué ses parcours synthétiques disponibles, puis désinstallé l’application en préservant les données de test. `test-installers.ps1` a également vérifié le raccourci, le refus d’un paquet altéré, la mise à jour et la désinstallation avec données préservées. Le test CLI v1 des résultats sur le binaire Release passe 1/1 avec contrôle du projet, de l’empreinte, de la copie, des collisions et du texte Unicode. Le staging et son verrou demeurent après refus automatique du nettoyage. Ces contrôles ne valident ni visuellement l’interface ni la parité complète des 18 modules; `/tools` reste actif.
## Snapshot r15 — résultats non bloquants et packager surveillé

Le ZIP `dist-native-20261002-r15/TrackContentDesktop-0.1.0.zip` fait 681 213 252 octets, SHA-256 `F604E560255D7F0F27351FBAD68198EF96401ABEED9F495732521B488653318B`. 7-Zip confirme les 47 601 fichiers, 4 296 dossiers et 1 904 395 635 octets extraits. `test-runtime-package.ps1` réussit depuis le paquet, hors dépôt, avec création de la base, CLI (18 modules, 2 pages et 81 scripts), scénarios CapCut synthétiques et désinstallation préservant les données. `artifact-cli.test.mjs` passe 1/1 sur le binaire r15.

Les actions de lecture, copie, empreinte et décodage des résultats partagés tournent dans un worker annulable et limité à une tâche; `test-package-process.ps1` teste le suivi borné de Cargo/tar, et `test-package-build-lock.ps1` refuse les constructions concurrentes sur le même dossier. La validation n’inspecte pas visuellement l’interface et ne complète pas la matrice de parité métier.

Les corrections ultérieures du panneau Animation des captures et de l’aperçu vidéo A/B Comparaison réutilisent les workers Desktop et ont passé les tests Rust, mais elles ne sont pas incluses dans le ZIP r15 ci-dessus. Le prochain assemblage doit être construit depuis les sources actuelles puis installé en profil temporaire avant de le présenter comme paquet à jour.

## Snapshot r16 — aperçus Animation des captures et Comparaison

Le ZIP `dist-native-20261002-r16/TrackContentDesktop-0.1.0.zip` fait 681 253 734 octets, SHA-256 `1E17103F4BC60047E71409355AB3E42E065CF03D5092AA1735ED9A4F6E51EB9C`. 7-Zip confirme 47 601 fichiers, 4 296 dossiers et 1 904 733 544 octets décompressés. Le binaire Release contient les sources actuelles, dont l’aperçu vidéo A/B vérifié par SHA-256 et les résultats Animation des captures raccordés au worker.

`test-installers.ps1` passe pour raccourci, installation, rejet d’un paquet altéré, mise à jour et désinstallation avec données conservées. `test-runtime-package.ps1` passe hors dépôt : installation, lancement GUI et SQLite, CLI 18 modules/2 pages/81 scripts, scénarios CapCut synthétiques, export stickman décodé, précontrôle HyperFrames et désinstallation sans suppression des données.

Le parcours GUI de l’aperçu Comparaison n’a pas été inspecté visuellement; le smoke vérifie le paquet et l’initialisation GUI, mais ne clique pas cette commande. La comparaison au registre média, les actions CapCut de Comparaison et la parité complète des 18 modules restent ouvertes.

## Snapshot r17 — registre média du module Comparaison

Le ZIP `dist-native-20261002-r17/TrackContentDesktop-0.1.0.zip` fait 681 259 687 octets, SHA-256 `8B86821CCF7BC052100B415D6D82D0149103308FBCBF92230E3EA1A96FCBD624`. 7-Zip confirme 47 601 fichiers, 4 296 dossiers et 1 904 759 875 octets décompressés. Le sélecteur de vidéos du registre média est limité au `projectId` actif; le binaire empaqueté expose l’action depuis `tool comparison`.

`test-runtime-package.ps1` passe hors dépôt : installation, lancement GUI/SQLite, CLI 18 modules/2 pages, 81 scripts, scénarios CapCut synthétiques, précontrôle HyperFrames hors réseau et désinstallation en conservant les données. `test-installers.ps1` confirme raccourci, installation, mise à jour, rejet d’un paquet altéré et désinstallation avec données conservées. Aucun brouillon CapCut utilisateur n’a été utilisé. Les aperçus audio/intro déjà présents dans les sources postérieures à r17 ne sont pas inclus dans ce ZIP; l’inspection visuelle GUI et la parité `/tools` restent ouvertes.

## Snapshot r18 — aperçus audio/intro de Comparaison

Le ZIP `dist-native-20261002-r18/TrackContentDesktop-0.1.0.zip` fait 681 266 620 octets, SHA-256 `BE9A20452CFACF8B5F5421E262A1148A036E61908D3D21560546ACB039C6112D`. 7-Zip confirme 47 601 fichiers, 4 296 dossiers et 1 904 790 471 octets décompressés. Le catalogue CLI installé annonce la recherche du registre média limitée au projet, le lecteur vidéo A/B/intro et la préécoute de l’audio importé.

`test-runtime-package.ps1` passe hors dépôt après vérification de la GUI/SQLite, CLI 18 modules/2 pages et 81 scripts, scénarios CapCut synthétiques, export stickman, précontrôle HyperFrames hors réseau et conservation des données. Une première exécution avait relevé un faux négatif dans une assertion sur des libellés français accentués; le test est maintenant fondé sur des fragments ASCII stables et la nouvelle exécution passe. `test-installers.ps1` valide raccourci, installation, mise à jour, rejet d’un paquet altéré et désinstallation en conservant les données. Le paquet ne vérifie pas le rendu visuel des boutons, la parité métier totale ou un projet CapCut utilisateur.

## Snapshot r19 — append CapCut Comparaison

Le ZIP `dist-native-20261002-r19/TrackContentDesktop-0.1.0.zip` fait 681 279 000 octets, SHA-256 `CDC86EC3190766E530E0A488DDFF13239AED1BD0F98D5884DD60F6AD1E00AF03`. 7-Zip confirme `Everything is Ok`, 47 602 fichiers, 4 296 dossiers et 1 904 841 085 octets décompressés.

Le smoke runtime a d’abord échoué à cause d’une assertion qui lisait `available_script_ids` à la racine du résultat `tool comparison`; `print_tool` définit ce champ sous `module`. Le test a été corrigé à `module.available_script_ids`, sans modifier le binaire. Le smoke relancé passe : installation temporaire, GUI/SQLite hors dépôt, CLI 18 outils/2 pages stickman/83 scripts, export stickman décodé par FFmpeg, scénarios CapCut, précontrôle HyperFrames hors réseau et désinstallation préservant les données. Un test d’intégration supplémentaire charge le service, le service de transaction et le runner Comparaison depuis les fichiers installés, puis vérifie sur brouillon synthétique l’identité exacte, le préflight sans écriture, l’append en fin de timeline, la préservation des pistes et des médias vidéo, l’accord des miroirs et zéro média importé. Un manifeste dont le SHA-256 ne correspond plus au reçu SQLite est refusé.

`test-installers.ps1` passe aussi : raccourci, installation, mise à jour, rejet d’un paquet altéré et désinstallation sans suppression des données. Les tests ne touchent à aucun brouillon utilisateur et n’inspectent pas visuellement la GUI. La parité métier `/tools` demeure partielle.

## Snapshot r20 — intégrité des scripts Compilation

Le ZIP `dist-native-20261002-r20/TrackContentDesktop-0.1.0.zip` fait 681 280 128 octets, SHA-256 `AA87E780203578BA8FFA7DFAB3AB8BD14484A2886159716BF50B0114BA57CAF0`. 7-Zip confirme 47 602 fichiers, 4 296 dossiers et 1 904 846 395 octets décompressés.

L’audit du package a trouvé que `capcut-compilation-native-runner.mjs` et `capcut-compilation-service.mjs` étaient copiés avec le dossier `tools`, mais absents du manifeste SHA-256 et du smoke. Les deux chemins sont maintenant dans les empreintes critiques; le smoke valide leur présence et vérifie les trois IDs Compilation exposés par `tool compilation`. Il charge ensuite les services de la vraie installation temporaire et exécute leurs cinq tests sur des fixtures. Le smoke runtime et `test-installers.ps1` passent. Les actions GUI et le flux de rendu complet ne sont pas couverts par ces tests.

## Snapshot r21 — catalogue et installateur

Le ZIP `dist-native-20261002-r21/TrackContentDesktop-0.1.0.zip` fait 681 280 285 octets, SHA-256 `743DF3C8594DD0ED21F65D2B8D36474BABE2752610834A8FE6AD6F9B9D2C2752`. 7-Zip confirme `Everything is Ok`, 47 602 fichiers, 4 296 dossiers et 1 904 846 442 octets décompressés. Le manifeste contient 33 fichiers critiques, y compris les deux scripts Compilation.

Le binaire r21 corrige les descriptions natives périmées des modules Comparaison, Compilation, Animation des captures et Variations visuelles. `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` passe (115 réussis, 0 échec, 1 ignoré). `test-runtime-package.ps1` et `test-installers.ps1` passent sur des profils temporaires : démarrage GUI/SQLite hors dépôt, CLI 18/2/83, append Comparaison chargé depuis les fichiers empaquetés, cinq tests Compilation sur les fichiers installés, tests synthétiques CapCut, précontrôle HyperFrames hors réseau, mise à jour/rejet d’archive altérée et données conservées après désinstallation. Aucun projet CapCut utilisateur n’a été ouvert ou modifié.

## Snapshot r22 — conversion des légendes Pro

Le ZIP `dist-native-20261002-r22/TrackContentDesktop-0.1.0.zip` fait 681 281 447 octets, SHA-256 `C1E606A78B3E58BFD7467E7B14330992147EF6D615D500B2D8A67E979ABAE371`. 7-Zip confirme `Everything is Ok`, 47 602 fichiers, 4 296 dossiers et 1 904 852 155 octets décompressés. Le manifeste hache 35 fichiers critiques, incluant Compilation et les deux scripts de conversion des légendes.

L’audit de `reuse` a découvert que `capcut-caption-native-runner.mjs` et `capcut-caption-conversion-service.mjs` étaient copiés dans `tools` sans empreinte dans le manifeste et que le smoke ne vérifiait pas le module. Les deux scripts sont maintenant critiques; le smoke vérifie les actions préflight/apply du catalogue `tool reuse` et exécute les quatre tests en important runner/service depuis le dossier installé : parsing fermé, idempotence des textes Pro, refus d’écriture sans approbation Desktop et sauvegarde vérifiée de chaque miroir sans écrasement.

`test-runtime-package.ps1` passe sur un profil temporaire avec les parcours Comparaison, Compilation, légendes Pro, Variation visuelle, Animation des captures, Dossiers, FFmpeg et précontrôle HyperFrames hors réseau. `test-installers.ps1` passe pour installation, mise à jour, raccourci, rejet d’un paquet modifié et désinstallation conservant les données. Ces scénarios n’écrivent que dans des dossiers et bases synthétiques; l’idempotence est validée, mais aucune conversion sur copie CapCut réelle ni aucun contrôle visuel de l’action egui n’a été exécuté.

## Snapshot r23 — intégrité du registre des scripts agents

Le ZIP `dist-native-20261002-r23/TrackContentDesktop-0.1.0.zip` fait 681 285 579 octets, SHA-256 `BD9377BAFF05E6D1D8EAB9DC0828F5146BA43A2E1F87858354CDF84FA25E4529`. 7-Zip confirme `Everything is Ok`, 47 603 fichiers, 4 296 dossiers et 1 904 865 779 octets décompressés. Le manifeste inclut 59 fichiers critiques.

L’audit des 83 scripts avait révélé que 23 des 32 points d’entrée locaux copiés dans le paquet n’étaient pas couverts par SHA-256. Le packager construit maintenant la liste depuis le registre, ajoute chaque fichier et l’auditeur au manifeste, puis vérifie le staging. Le smoke relance ce même auditeur depuis l’installation temporaire et confirme que les 32/32 fichiers sont présents, hachés et conformes; le nombre de scripts est également comparé au catalogue CLI. Le helper est un outil de packaging, pas une nouvelle commande de production.

`test-runtime-package.ps1 -PackageRoot <archive.zip>` extrait le ZIP dans un dossier temporaire, puis passe : démarrage GUI/SQLite hors dépôt, CLI 18 modules/2 pages stickman/83 scripts, services installés Comparaison/Compilation/légendes Pro, fixtures CapCut, export stickman décodé avec FFmpeg, précontrôle HyperFrames sans réseau et données conservées après désinstallation. L’installation copie donc les fichiers depuis le ZIP réellement livré, pas depuis le staging de compilation. `test-installers.ps1` passe pour le raccourci, l’installation, la mise à jour, le rejet d’un paquet altéré et la désinstallation. Le parseur PowerShell du script modifié passe également.

La parité complète des 18 modules et l’inspection visuelle restent inachevées. Les tests ont utilisé uniquement des fixtures synthétiques; aucun brouillon CapCut utilisateur n’a été ouvert ou écrit.

## Snapshot r24 — catalogue HyperFrames et smoke depuis l’archive

Le ZIP `dist-native-20261002-r24/TrackContentDesktop-0.1.0.zip` fait 681 286 476 octets, SHA-256 `09F5414E3B1B0ECD35DC76A6A607D29DE6AABCCA75DE385400FD4E121FC17997`. 7-Zip confirme `Everything is Ok`, 47 603 fichiers, 4 296 dossiers et 1 904 869 073 octets décompressés. Le manifeste garde 59 fichiers critiques et l’auditeur confirme 32/32 points d’entrée locaux pour 83 scripts.

Le smoke prend maintenant l’archive ZIP en entrée, l’extrait sous `%TEMP%`, vérifie le manifeste puis installe depuis cette extraction; le cycle complet passe sur r24 : démarrage GUI/SQLite hors dépôt, CLI 18 modules/2 pages stickman/83 scripts, parcours CapCut sur fixtures, HyperFrames sans réseau et données préservées après désinstallation. `test-installers.ps1` passe également pour le raccourci, la mise à jour, le rejet d’un paquet altéré et la désinstallation.

Le binaire corrige le statut HyperFrames visible par l’agent : l’interface egui de précontrôle/rendu, la confirmation, la progression, l’annulation et les résultats existaient déjà; le catalogue les omettait. `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` passe (115 réussis, 0 échec, 1 ignoré). Le rendu réel depuis egui, le lecteur dédié du module, l’inspection visuelle et la parité des 18 modules restent à valider.

## Snapshot r26 — contrôles HyperFrames hors réseau

Le ZIP `dist-native-20261002-r26/TrackContentDesktop-0.1.0.zip` fait 681 289 107 octets, SHA-256 `C3CF73DD1F4A723D875BF066BC1F90151441452C9A3B99BB90E2FD8D46B93053`. 7-Zip confirme `Everything is Ok`, 47 604 fichiers, 4 296 dossiers et 1 904 873 383 octets décompressés. Le manifeste hache 59 fichiers critiques et l’auditeur confirme 32/32 points d’entrée pour les 83 scripts du registre.

Le smoke r25 avait relevé que `hyperframes check` déclenchait au démarrage une vérification de `registry.npmjs.org` et une lecture du manifeste GitHub des skills; la vérification précédente bloquait ces `fetch` après leur lancement, ce qui rendait la prétention « sans réseau » fausse. Le patch de packaging d’HyperFrames 0.8.41 désactive maintenant les vérifications automatiques de version et de skills, l’installation de fond et les téléchargements de polices distantes. Le packager échoue si la version, le point d’insertion ou le bloc de contrôle amont ne correspond pas; il vérifie aussi la présence des marqueurs et l’absence de l’ancien appel réseau dans le staging.

`test-offline-patch.test.mjs` passe 2/2 : patch idempotent et refus d’une structure amont modifiée sans écriture partielle. `test-runtime-package.ps1 -PackageRoot <archive.zip>` passe avec code 0 depuis l’extraction puis l’installation temporaires : GUI/SQLite, CLI 18 modules et 2 pages stickman, 83 scripts, 32/32 points d’entrée, scénarios CapCut synthétiques, FFmpeg, précontrôle et `hyperframes check` avec le garde `fetch` actif et zéro tentative, puis désinstallation préservant les données. `test-installers.ps1` passe pour raccourci, rejet de paquet altéré, mise à jour et désinstallation.

Le patch supprime les vérifications automatiques du bundle livré; une commande HyperFrames explicite d’administration ou un rendu réel n’est pas couvert par ce smoke. Le rendu depuis l’interface egui, la validation visuelle du module, l’essai sur copie CapCut réelle et la parité complète des 18 modules restent à faire.

## Snapshot r27 — recherche du catalogue médias

Le ZIP `dist-native-20261002-r27/TrackContentDesktop-0.1.0.zip` fait 681 299 845 octets, SHA-256 `679EA16CC6DE9FAB0F74804A830A9AF740BF064905676074143F91A8B6CC7E6A`. 7-Zip confirme `Everything is Ok`, 47 604 fichiers, 4 296 dossiers et 1 904 904 119 octets décompressés. Le manifeste couvre 59 fichiers critiques et l’auditeur vérifie 32/32 points d’entrée locaux pour les 83 scripts.

Le catalogue médias permet maintenant une recherche commune à la GUI et au CLI sur l’identifiant, la source, le nom, le type, la surface, la classification, la lignée, les segments, les notes et les traitements; une requête multi-mots exige chaque terme mais peut les faire correspondre dans des champs distincts. `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml` passe (116 réussis, 0 échec, 1 test D1 local ignoré). Le smoke PowerShell du ZIP extrait puis installé réussit avec code 0; sa fixture SQLite confirme `media search` sur l’identifiant et la note, puis vérifie qu’une requête sans correspondance renvoie un catalogue et un résumé vides. Il confirme aussi le démarrage GUI/SQLite, CLI 18 modules/2 pages/83 scripts, 32/32 points d’entrée, les parcours CapCut synthétiques existants, FFmpeg, HyperFrames hors réseau et la désinstallation avec données conservées. Le smoke étendu rejoué sur le dossier installé r27 exécute aussi `video.dynamic-text-preflight`; Remotion, FFmpeg et Chromium sont détectés pour le profil 540×960, sans créer de fichier résultat. Le rendu MP4 lui-même n’est pas exécuté par ce précontrôle.

La parité complète des modules reste inachevée. La recherche GUI n’a pas encore de contrôle visuel automatisé; aucune opération sur un brouillon CapCut utilisateur n’a été lancée.

## Snapshot r28 — lecteur vidéo partagé dans Motion et statuts alignés

Le ZIP `dist-native-20261002-r28/TrackContentDesktop-0.1.0.zip` fait 681 297 542 octets, SHA-256 `5A522E6931F55D5700A9E73BB595ED216CD212B31E4444245412BF9B45E3045A`. 7-Zip confirme `Everything is Ok`, 47 604 fichiers, 4 296 dossiers et 1 904 897 957 octets décompressés. Le manifeste hache 59 fichiers critiques et l’auditeur confirme 32/32 points d’entrée locaux pour les 83 scripts.

L’écran Motion réutilise maintenant les actions vérifiées d’artefacts, « Aperçu intégré » et le lecteur vidéo partagé Desktop au lieu de lancer le lecteur Windows externe. Les descriptions du catalogue pour Motion, Texte dynamique et Quiz vidéo indiquent le lecteur partagé; le README décrit correctement le workspace Remotion déjà raccordé et ses limites séparées. `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml` passe : 116 réussis, 0 échec, 1 test local D1 ignoré.

`test-runtime-package.ps1 -PackageRoot <archive.zip>` réussit avec code 0 depuis le ZIP r28 extrait puis installé temporairement : GUI/SQLite, CLI 18 modules/2 pages/83 scripts, 32/32 points d’entrée, recherche médias, précontrôle Texte dynamique sans sortie, parcours Comparaison/Compilation/légendes Pro, fixtures CapCut synthétiques, FFmpeg, HyperFrames sans réseau et désinstallation conservant les données. `test-installers.ps1` passe pour raccourci, installation, mise à jour, rejet d’un paquet altéré et désinstallation; `test-project-dossier-create.ps1` réussit 1/1 sur fixture. Seuls des profils temporaires et fixtures ont été utilisés; aucun projet CapCut utilisateur n’a été ouvert ou modifié.

Le test du paquet ne lance pas de rendu Remotion et ne valide pas visuellement les lecteurs ou les formulaires Motion installés. La migration fonctionnelle et visuelle des 18 modules reste incomplète; aucune interface métier n’est déclarée complète.

## Snapshot r31 — HyperFrames et ordonnanceur partagé

Le ZIP `dist-native-20261002-r31/TrackContentDesktop-0.1.0.zip` fait 681 302 664 octets, SHA-256 `567D50ED7573497CFC2641499A7D5DC3F3DEE236003E4CFF97C862C0CFF8621C`. L’assembleur officiel a terminé avec code 0. 7-Zip confirme `Everything is Ok`, 47 605 fichiers, 4 296 dossiers et 1 904 912 397 octets décompressés. Le manifeste couvre 62 fichiers critiques et les 32 points d’entrée locaux des 83 scripts.

HyperFrames réutilise maintenant les actions et le lecteur d’artefacts partagés, vérifie les empreintes, affiche l’historique complet du projet et distingue une durée inconnue. Node recoupe les baux hérités avec leur réservation persistée et inscrit les enfants; Rust résout le même dossier utilisateur du scheduler. Le moteur HyperFrames borne ses workers au budget CPU accordé. Les tests Rust passent : 118 réussis, 0 échec, 1 ignoré. Les tests Node ciblés passent 28/28, puis HyperFrames/baux 8/8 après le dernier ajustement. ESLint ciblé et `scripts:doctor` passent.

Le contrat d’installateur passe : installation, raccourci, mise à jour, rejet d’un paquet altéré et désinstallation conservant les données. Deux essais du smoke ont révélé des défauts d’encodage du test sous Windows PowerShell 5.1 : source UTF-8 sans BOM interprété en ANSI, puis journal UTF-8 relu sans encodage explicite. Le catalogue était correct et le moteur CapCut terminait avec code 0. Le harness corrigé conserve le BOM, force les sorties natives en UTF-8 et lit explicitement les journaux en UTF-8; ses phases et erreurs sont affichées avant le nettoyage, avec conservation facultative du profil échoué.

Le smoke corrigé a ensuite passé avec code 0 depuis le dossier issu du ZIP extrait et vérifié, installé dans un nouveau profil hors dépôt. Il couvre GUI/SQLite, CLI 18/2/83, 32 points d’entrée, médias, préflight Texte dynamique, plan Rust CSV et rejeu, dossiers, services et écritures CapCut synthétiques, ressources stickman et vrai rendu HyperFrames. MP4/WebM sont décodables en 1080×1920 pour la durée de la composition; leurs empreintes et le rapport sont vérifiés. Trois processus sont enregistrés dans le bail; la seconde tentative, annulée par marqueur préexistant, supprime ses sorties et préserve les sorties achevées. La garde Node `fetch` ne relève aucune tentative. Désinstallation et données conservées passent.

Le rapport du runner donne `startedAt=2026-10-02T13:41:42.067Z`, `completedAt=2026-10-02T13:42:49.973Z` (67 906 ms pour cette plage du rendu uniquement). Le lancement du test ne passe pas par l’historique du gestionnaire de scripts : la durée totale de l’opération, installation et préparation comprises, est inconnue. Aucun pic RAM/CPU, parcours GUI approuvé complet ou compte Windows distinct n’est validé par ces résultats. Les évolutions Comparaison/historiques et arrêt des descendants au délai sont après le staging r31 et attendent le paquet suivant.

## Snapshot r32 — annulation active et tests embarqués

Le ZIP fait 681 316 329 octets, SHA-256 `1F77F89379A4348EE60614E7D8BA052B10BFED2F3139FB88C2EA86BB8BDFFEBB`. 7-Zip confirme `Everything is Ok`, 47 610 fichiers, 4 297 dossiers et 1 904 950 838 octets décompressés. L’assembleur officiel vérifie 68 fichiers critiques et 32/32 points d’entrée des 83 scripts; les tests requis par le smoke sont inclus et empreintés.

Le smoke est lancé depuis le script embarqué, puis extrait et installe le ZIP dans un profil temporaire hors dépôt. Code 0 : GUI/SQLite, CLI, worker CSV/rejeu, dossiers, scripts et CapCut synthétiques, ressources, rendu MP4/WebM et annulation pendant la capture ou l’encodage. La transaction temporaire est retirée après contrôle du parent canonique et des liens; les autres sorties restent présentes et le statut vaut `cancelled`. Les tests de lifecycle vérifient aussi le délai, l’arrêt des descendants et le refus d’une jonction. La garde Node `fetch` ne relève aucune tentative.

Le rapport de rendu couvre `startedAt=2026-10-02T14:27:54.826Z` à `completedAt=2026-10-02T14:29:01.677Z`, soit 66 851 ms pour cette plage du runner. Durée totale inconnue sans horodatages du gestionnaire; pic RAM/CPU et GUI métier non mesurés. Les rapports Comparaison et les trois historiques complets sont inclus, mais leur inspection visuelle reste à faire. L’audit constate ensuite que les modèles Whisper manquent encore dans r32 : ils sont ajoutés au prochain assemblage. La migration intégrale reste inachevée.

## Snapshot r33 — modèles Whisper et mesure de l’arbre de processus

ZIP : 738 876 874 octets, SHA-256 `E4115F5F9F54FFA17E63DE3C45D98D36472A97C53DC851A27A70CC3A64600412`. 7-Zip confirme `Everything is Ok`, 47 614 fichiers, 4 298 dossiers et 1 965 559 701 octets décompressés. Le manifeste vérifie 85 fichiers critiques et les 32 points d’entrée des 83 scripts.

Le smoke livré dans r33, exécuté contre le ZIP extrait puis installé dans un profil temporaire hors dépôt, passe avec code 0 : démarrage natif/SQLite, CLI 18/2/83, worker CSV/rejeu, dossiers, services et append CapCut synthétiques, ressources, rendu HyperFrames et annulation active avec nettoyage. Whisper/VAD chargent réellement les deux modèles copiés, produisent le JSON attendu et préservent les empreintes des modèles et de la source. Désinstallation et conservation des données passent. Le compte Windows est toujours kevin, avec un profil temporaire; aucun compte distinct ni parcours GUI approuvé n’est validé.

Le rendu HyperFrames couvre `2026-10-02T15:32:00.491Z` à `2026-10-02T15:33:13.175Z`, soit 72 684 ms selon le runner. Durée totale inconnue sans les horodatages du gestionnaire. Un observateur de processus externe, ajouté après le staging r33, collecte 70 échantillons de `15:29:26.4657327Z` à `15:35:47.9642907Z` : working sets cumulés au plus 1 347 227 648 octets, mémoire privée cumulée au plus 1 354 690 560 octets et CPU au plus 42,46 % de la machine parmi les échantillons. La collecte commence après le début du test; les processus courts peuvent être absents et les pages partagées comptées plusieurs fois. Le rapport `runtime-resource-samples.json` expose ces limites. Ces chiffres ne prouvent pas les maxima matériels ni les performances du flux complet demandé.

Le chargement des modèles corrige une dépendance manquante; il ne valide pas Speech/Audacity sur une voix réelle. La matrice des 18 modules demeure partielle et `/tools` reste actif.

## Snapshot r36 — contention du mutex et helpers réellement livrés

r35 était intégralement lisible par 7-Zip et son smoke confirmait l’installation no-profile, mais le test du rendu échouait quand une lecture périodique du scheduler recevait `EPERM` sur `scheduler.lock`. La pile pointait `open(..., "wx")` dans le scheduler du paquet pendant que le rendu détenait le même mutex. Un test déterministe simule ce retour Windows avec le fichier présent. `resource-scheduler.mjs` vérifie désormais l’existence avant de traiter `EPERM` comme une contention, réessaie si le verrou disparaît et laisse remonter les erreurs de permission si le chemin n’existe pas.

Le ZIP r36 `dist-native-20261002-r36/TrackContentDesktop-0.1.0.zip` fait 739 005 017 octets, SHA-256 `791C759989D7C7BB31A3E2DAEB0D0CE14E15B464F783C778B0A68AA322983FE1`. 7-Zip : `Everything is Ok`, 47 619 fichiers, 4 298 dossiers et 1 965 767 342 octets décompressés. Le Release Rust est resté identique au binaire r35; le nouveau snapshot embarque le scheduler corrigé, l’import explicite des modules PowerShell et le harnais d’installation corrigé.

`test-runtime-package.ps1 -PackageRoot <ZIP r36> -RenderHyperFrames` passe avec code 0 depuis l’archive extraite : Install/Uninstall du ZIP dans des processus PowerShell `-NoProfile`, démarrage GUI et SQLite, CLI 18 modules/2 pages/83 scripts, 32 points d’entrée hachés, fixtures CapCut, exports HyperFrames, rendu MP4/WebM/rapport vérifiés, annulation pendant le moteur et nettoyage, Whisper/VAD chargés et désinstallation préservant les données. La sonde du scheduler a suivi le rendu et le test HyperFrames passe 1/1; le test modèles passe 1/1. Le profil `LOCALAPPDATA` était temporaire sous le compte `kevin`; aucun compte Windows distinct ni action GUI approuvée n’a été validé. Les pics mémoire ne sont pas mesurés. La migration fonctionnelle des 18 modules, l’import D1/IndexedDB et le flux complet CapCut restent à faire.

## Snapshot r37 — action Speech sur copie et installation locale

Le ZIP `dist-native-20261002-r37/TrackContentDesktop-0.1.0.zip` fait 739 055 881 octets (704,8 Mio), SHA-256 `B8AD30BD6E90DD0EE67A3A163115D7FB87CE7C005CB1DFB892284FAC3264E14A`. 7-Zip confirme `Everything is Ok`, 47 620 fichiers, 4 298 dossiers et 1 965 943 301 octets décompressés. L’assembleur a vérifié 86 empreintes critiques et 84 scripts/32 fichiers de points d’entrée.

La suite Rust passe : 121 réussis, 0 échec, 1 ignoré. `tests/speech-native-runner.test.mjs` passe 7/7, y compris la demande liée par SHA-256, les contextes visuels sérialisés par Rust et l’approbation/scheduler `speech.separate-copy`. `node --check` et `git diff --check` passent.

Le smoke r37 a extrait le ZIP et installé une copie temporaire depuis l’archive. Il a atteint le contrôle CLI, démarré la GUI/SQLite, vérifié les ressources HyperFrames, les fixtures CapCut, le contrat Speech et le rendu HyperFrames MP4/WebM ainsi que l’annulation active/nettoyage. Le test de chargement Whisper/VAD a créé son WAV de test, puis le scheduler l’a gardé en attente : mémoire libre mesurée 11 445 Mio, contre 14 336 Mio requis (estimation 6 144 Mio plus réserve 8 192 Mio). La validation a été interrompue plutôt que de réduire la réserve; le smoke complet et sa désinstallation finale n’ont donc pas rendu leur marqueur de réussite. Le profil temporaire interrompu est conservé pour diagnostic sous `%LOCALAPPDATA%\Temp\track-content-runtime-package-test-82c89e674d1c4a489f1ed892cfee5e7f`.

L’installateur r37 a ensuite remplacé la version sous `%LOCALAPPDATA%\Programs\Track Content Desktop`, créé le raccourci Menu Démarrer, et la commande `tools` installée retourne 18 modules et 2 pages de référence. La fiche Speech expose `speech.separate-copy`; l’empreinte du runner installé correspond au manifeste. SHA-256 de `track-content.db` avant/après : `A00E039A699D5BEFE2A09DC31105BFDDC9B594F1ED82B3C78580CBE3B09514B7`, identique. Aucun brouillon CapCut utilisateur n’a été ouvert ou modifié.

La séparation Speech n’a pas été exécutée sur la fixture CapCut; le test installé n’a pas terminé le chargement des moteurs; aucun compte Windows distinct, import d’archive utilisateur réel, parcours complet de chaque écran, mesure de performance ou parité intégrale des 18 modules n’est validé. `/tools` doit rester actif et la migration intégrale demeure inachevée.
