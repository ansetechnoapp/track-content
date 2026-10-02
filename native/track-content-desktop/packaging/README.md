# Packaging Windows par utilisateur

Diagnostic des vues depuis les sources : `cargo build --locked --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml`, puis `node native/track-content-desktop/packaging/test-gui-snapshots.mjs --executable <binaire absolu> --output-dir <nouveau dossier absolu> --working-dir <racine absolue>`. `--surface <id>` limite la série à une vue. Le helper lit le catalogue, crée une fixture sous TEMP, neutralise les interactions, capture les vrais pixels egui et contrôle plans/révisions. Les PNG et leur manifeste restent consultables pour inspection. La feature n’est pas activée dans le paquet standard. Les captures ne valident ni les actions GUI, ni les approbations, ni les parcours CapCut; ces ajouts sont après le staging r33.

`Measure-DesktopProcess.ps1 -RootProcessId <pid> -OutputPath <rapport.json>` observe un processus déjà démarré et ses descendants, y compris ceux qui survivent à leur parent. Le rapport expose l’intervalle, les échantillons, les pics observés de working sets/mémoire privée et le CPU rapporté à tous les processeurs logiques. Il refuse l’écrasement. La collecte ne couvre que la plage d’observation; elle peut manquer les processus courts et compter des pages partagées plusieurs fois. Elle ne remplace pas les horodatages du gestionnaire pour la durée totale ni les mesures du flux métier complet. Ce helper est ajouté après le staging r33.

`Prepare-DesktopRuntime.ps1` construit le runtime autonome depuis les versions locales Node 22.23.3, Bun 1.3.5 et FFmpeg/FFprobe, puis récupère Python 3.14.8 et ses wheels Windows depuis python.org/PyPI, HyperFrames 0.8.41 avec pnpm et Chrome Headless Shell 154.0.8037.92 depuis les dépôts officiels. Il vérifie les empreintes officielles disponibles, les versions, les imports Python, les encodeurs FFmpeg et l’absence de liens non portables; le fichier `runtime-provenance.json` conserve les versions et empreintes. Le cache de téléchargement reprend les transferts interrompus sous `%TEMP%\TrackContentDesktopRuntimeBuildCache\downloads`.

`Build-DesktopPackage.ps1` prépare ensuite un dossier et une archive ZIP hors ligne à partir de ce runtime. Le paquet range HyperFrames sous `runtime/hyperframes`, comme le demandent ses runners natifs et Remotion. Avant la compilation, l’assembleur applique un correctif contrôlé sur HyperFrames 0.8.41 qui désactive les requêtes de polices à Google Fonts, les vérifications automatiques de version et de manifeste de skills, ainsi que la planification des mises à jour distantes; le build échoue si la structure du bundle change. Les mises à jour du runtime HyperFrames sont livrées avec le paquet Desktop. Il contrôle aussi Remotion/SVGO, la mémoire et l’espace. `pnpm install` utilise `--offline --ignore-scripts`; l’assembleur n’exécute pas de scripts d’installation et ne télécharge aucun moteur. Par défaut, le runtime attendu se trouve dans `native/track-content-desktop/runtime/`; `-RuntimeRoot` permet d’en indiquer un autre.

La compilation Cargo utilise désormais le manifeste copié dans le staging, avec son lockfile et ses 14 ressources intégrées HyperFrames/stickman, précontrôlées avant l’assemblage et inscrites dans le manifeste d’intégrité. Pour un travail concurrent, `-SourceRoot <snapshot cohérent>` permet de figer l’entrée. `-ResumeStagingRoot <OutputRoot/.staging-...>` reprend un staging réel après un échec en conservant les dépendances déjà installées; source et staging repris doivent rester distincts. Les gardes de versions, le mode Cargo `--locked`, l’audit et le verrou exclusif restent appliqués. `CARGO_TARGET_DIR` peut partager un cache de compilation; les sources utilisées restent celles du staging.

Le correctif amont versionné se teste sans toucher au runtime avec :

```powershell
& .\native\track-content-desktop\runtime\node.exe --test .\native\track-content-desktop\packaging\hyperframes-runtime\test-offline-patch.test.mjs
```

`Install-TrackContentDesktop.ps1` installe un paquet préparé dans `%LOCALAPPDATA%\Programs\Track Content Desktop`, crée un raccourci dans le menu Démarrer et conserve les données sous `%LOCALAPPDATA%\TrackContent\Desktop`. Il ne demande pas d’élévation. `Uninstall-TrackContentDesktop.ps1` retire l’application et le raccourci sans supprimer la base, les médias ou les autres données utilisateur.

Le paquet doit contenir `desktop-package.json`. Le manifeste version 1 liste le lanceur et les fichiers d’entrée critiques avec leurs empreintes SHA-256; l’installation refuse un fichier manquant, un chemin sortant du paquet ou une empreinte différente. Le remplacement d’une installation existante passe par un dossier temporaire et restaure l’ancienne version si la copie échoue.

Le manifeste ajoute automatiquement tous les points d’entrée locaux référencés par les scripts enregistrés. Le packager vérifie les empreintes dans le staging; le smoke du paquet extrait le ZIP et refait le contrôle depuis son installation isolée.

Speech et Audacity retrouvent leurs modèles dans `models/` du paquet : `ggml-base.bin` et `ggml-silero-v6.2.0.bin`, déjà présents localement. `Build-DesktopPackage.ps1` accepte `-ModelRoot` (défaut : `models/` du dépôt), contrôle leur en-tête GGML et le démarrage de Whisper avant la copie, puis vérifie les copies et consigne provenance, taille et SHA-256 dans `models/models-provenance.json`. Modèles, moteur et bibliothèques CPU sont inscrits dans le manifeste. Aucun modèle n’est téléchargé par ce chemin.

Le smoke charge effectivement ces modèles sur un WAV synthétique de deux secondes, avec Whisper forcé sur CPU (2 threads, estimation 6144 Mio et verrou `heavy-render`). Le résultat JSON, le chargement VAD et les empreintes des modèles/source sont contrôlés hors dépôt; ce test ne valide pas le parcours GUI Speech, la qualité sur une voix réelle ni un pic mémoire.

L’assembleur inclut aussi les tests CapCut requis par le smoke et les tests de baux/lifecycle dans `tests/`, avec leurs empreintes. Le smoke et le test de rendu sont contrôlés dans le manifeste; leur exécution depuis la distribution utilise les services installés sans retrouver les tests du dépôt.

Chaque assemblage verrouille exclusivement son `OutputRoot` avec `.desktop-package-build.lock`. Une deuxième instance dirigée vers le même dossier échoue avant la compilation, ce qui évite que deux `tar.exe` réécrivent simultanément la même archive. La garde est testée par :

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\test-package-build-lock.ps1
```

Cargo et tar utilisent `Invoke-PackageProcess.ps1` : attente du processus parent, délai de 30 minutes, progression toutes les 30 secondes et arrêt de son arbre au dépassement. Les journaux `cargo.*.txt` et `archive.*.txt` restent dans `OutputRoot`, hors du ZIP. Un échec conserve le staging pour diagnostic; utiliser un nouveau dossier de sortie pour un nouvel essai. Le comportement des codes de sortie, journaux, descendants et délais se vérifie avec `powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\test-package-process.ps1`.

Exécution depuis un dossier extrait :

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\Prepare-DesktopRuntime.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\Build-DesktopPackage.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\Install-TrackContentDesktop.ps1
```

Test du contrat d’installation et de désinstallation dans un LocalAppData temporaire :

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\test-installers.ps1
```

Après un assemblage complet, passer directement le ZIP au smoke. Il l’extrait sous `%TEMP%`, vérifie le manifeste puis installe depuis cette extraction dans un `LOCALAPPDATA` temporaire. La validation vérifie la CLI installée (18 modules, 2 pages stickman, scripts agents), les parcours CapCut sur fixtures, HyperFrames hors réseau et la conservation des données :

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\test-runtime-package.ps1 -PackageRoot .\native\track-content-desktop\dist-native-20261002-r28\TrackContentDesktop-0.1.0.zip
```

Ajouter `-RenderHyperFrames` pour valider un vrai rendu de la composition embarquée et son annulation depuis le profil installé. Ce contrôle facultatif réserve 4096 Mio/2 threads avec `heavy-render`, vérifie les empreintes MP4/WebM/rapport, les dimensions/durée via FFprobe, le décodage FFmpeg, le suivi des processus enfants et le nettoyage des sorties annulées. Le garde réseau reste actif. Il ne simule aucune confirmation humaine ni clic GUI et ne mesure pas le pic mémoire. Le smoke standard teste aussi la création, l’exécution et la reprise d’un plan Rust de lecture CSV avec le même scheduler utilisateur que les scripts Node.

Le smoke utilise un source UTF-8 avec BOM et force les sorties natives en UTF-8 pour Windows PowerShell 5.1. Ses messages indiquent les phases et affichent l’erreur avant le nettoyage. Ajouter `-KeepFailedProfile` pour conserver uniquement le profil temporaire d’un test échoué, afin d’inspecter les fichiers, SQLite et journaux; le test affiche alors son chemin. Un test réussi nettoie toujours son profil.

Le snapshot r36 inclut les ressources HyperFrames et le harnais les exporte depuis l’installation ZIP, en vérifie le catalogue, les tailles et SHA-256 puis valide les deux vidéos avec FFprobe. Le smoke invoque aussi les scripts Install/Uninstall extraits du ZIP dans un nouveau processus Windows PowerShell `-NoProfile`. Le rendu installé vérifie en parallèle le scheduler; r35 a révélé puis permis de corriger le cas où Windows renvoyait `EPERM` pour une tentative d’ouverture exclusive d’un mutex déjà présent. Les résultats sont détaillés dans [`docs/packaging-validation.md`](../docs/packaging-validation.md).

Le parcours création/reprise de projet a aussi un smoke test ciblé sur un profil temporaire avec brouillon CapCut synthétique :

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\test-project-dossier-create.ps1 -PackageRoot .\native\track-content-desktop\dist-native-20261002-r28\TrackContentDesktop-0.1.0
```

Le test valide le runner et la CLI empaquetés, l’approbation et le bail, l’identité du brouillon, les documents et l’Index, puis le rejeu idempotent. Il n’ouvre ni ne modifie un projet CapCut utilisateur.

Le smoke complet du paquet exécute aussi `test-capcut-append-runtime.mjs` sur le brouillon CapCut synthétique du profil temporaire. Il encode deux courts médias avec FFmpeg embarqué, ajoute Variation visuelle et Animation des captures comme pistes supplémentaires, puis contrôle la conservation des pistes source, le `draftId`, les deux miroirs JSON, la piste finale et la liaison SQLite exacte. CapCut doit être fermé; le script échoue avant l’action si un processus CapCut est détecté. Aucun brouillon utilisateur n’est utilisé.

Validation historique du snapshot r8 le 1 octobre 2026 : son smoke complet s’est terminé avec code 0, y compris l’installation temporaire, le démarrage GUI/base SQLite, la CLI (18 modules, 2 pages stickman, 79 scripts), les commandes allowlistées de synchronisation vocale, la création/reprise Dossiers sur fixture CapCut, l’aperçu Dossiers, le plan CapCut, FFmpeg/HyperFrames et la désinstallation avec conservation des données.

Le runtime et les binaires sont générés localement et ignorés par Git. Le backend audio du binaire r9 utilise `waveOutSetVolume` sur le handle du lecteur afin que son volume 0–100 reste isolé par lecture. Le test Windows couvre le transport avec un WAV muet; une écoute avec son audible reste à valider. Le snapshot r9 est disponible dans `native/track-content-desktop/dist-native-20261001-r9/TrackContentDesktop-0.1.0/`; l’archive vérifiée est `native/track-content-desktop/dist-native-20261001-r9/TrackContentDesktop-0.1.0.zip`. Elle fait 680 682 307 octets (SHA-256 `6CDE03FD8CC0FF44D3AFDD7043EABDCADE06347CD83575EBCAD5D9D949AF18F4`) et passe 7-Zip : 47 588 fichiers, 4 295 dossiers, 1 902 178 879 octets décompressés. Le manifeste vérifie 20 fichiers critiques. `test-runtime-package.ps1` et `test-installers.ps1` passent avec code 0 : installation et démarrage GUI/base SQLite hors dépôt, CLI 18 modules/2 pages stickman/79 scripts, synchronisation vocale allowlistée, fixture CapCut pour création/reprise Dossiers et aperçu, plan CapCut, MP4 stickman décodé, précontrôle HyperFrames hors réseau, raccourci/rejet d’un paquet altéré/mise à jour/désinstallation, données conservées. Le test Rust vérifie en plus l’annulation par blocs de l’import Dossiers, le nettoyage du fichier provisoire et sa reprise idempotente; le smoke empaqueté n’exerce pas l’annulation GUI. La GUI n’a pas été inspectée visuellement et la parité des interfaces métier reste incomplète; profil navigateur réel, rendu HyperFrames complet, écoute audio réelle et opérations sur copie CapCut/Audacity restent à valider. Le contrôle CapCut appelle `tasklist.exe` depuis `System32`; le compteur Dossiers du smoke est compatible Windows PowerShell 5.1.

Snapshot vérifié le 2 octobre 2026 : l’archive r14 est `dist-native-20261002-r14/TrackContentDesktop-0.1.0.zip`, 681 190 028 octets, SHA-256 `AD49F2A73BBFD23A53BD0BA1502EBA8181A660AEF1621D524DA0C149EB86AAD7`. 7-Zip vérifie 47 600 fichiers. Le smoke temporaire d’installation, de démarrage GUI, de CLI 18/2/81 et de désinstallation avec conservation des données passe; le test `artifacts text/export` du binaire Release passe aussi. L’archive a été terminée depuis le staging du script après un arrêt non expliqué de son processus. Elle ne valide pas la parité complète des modules `/tools` ni une inspection visuelle.
