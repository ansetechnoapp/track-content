# Packaging Windows par utilisateur

`Prepare-DesktopRuntime.ps1` construit le runtime autonome depuis les versions locales Node 22.23.3, Bun 1.3.5 et FFmpeg/FFprobe, puis récupère Python 3.14.8 et ses wheels Windows depuis python.org/PyPI, HyperFrames 0.8.41 avec pnpm et Chrome Headless Shell 154.0.8037.92 depuis les dépôts officiels. Il vérifie les empreintes officielles disponibles, les versions, les imports Python, les encodeurs FFmpeg et l’absence de liens non portables; le fichier `runtime-provenance.json` conserve les versions et empreintes. Le cache de téléchargement reprend les transferts interrompus sous `%TEMP%\TrackContentDesktopRuntimeBuildCache\downloads`.

`Build-DesktopPackage.ps1` prépare ensuite un dossier et une archive ZIP hors ligne à partir de ce runtime. Le paquet range HyperFrames sous `runtime/hyperframes`, comme le demandent ses runners natifs et Remotion. Avant la compilation, l’assembleur applique un correctif contrôlé sur HyperFrames 0.8.41 qui désactive les requêtes de polices à Google Fonts; le build échoue si le bundle a changé. Il contrôle aussi Remotion/SVGO, la mémoire et l’espace. `pnpm install` utilise `--offline --ignore-scripts`; l’assembleur n’exécute pas de scripts d’installation et ne télécharge aucun moteur. Par défaut, le runtime attendu se trouve dans `native/track-content-desktop/runtime/`; `-RuntimeRoot` permet d’en indiquer un autre.

`Install-TrackContentDesktop.ps1` installe un paquet préparé dans `%LOCALAPPDATA%\Programs\Track Content Desktop`, crée un raccourci dans le menu Démarrer et conserve les données sous `%LOCALAPPDATA%\TrackContent\Desktop`. Il ne demande pas d’élévation. `Uninstall-TrackContentDesktop.ps1` retire l’application et le raccourci sans supprimer la base, les médias ou les autres données utilisateur.

Le paquet doit contenir `desktop-package.json`. Le manifeste version 1 liste le lanceur et les fichiers d’entrée critiques avec leurs empreintes SHA-256; l’installation refuse un fichier manquant, un chemin sortant du paquet ou une empreinte différente. Le remplacement d’une installation existante passe par un dossier temporaire et restaure l’ancienne version si la copie échoue.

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

Après un assemblage complet, vérifier l’installateur réel, la CLI installée (18 modules et 2 pages stickman), le plan CapCut en lecture seule exécuté sur une fixture temporaire, le précontrôle HyperFrames et la conservation des données dans un LocalAppData temporaire :

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\native\track-content-desktop\packaging\test-runtime-package.ps1 -PackageRoot .\native\track-content-desktop\dist-native-20261001-r5\TrackContentDesktop-0.1.0
```

Le runtime et les binaires sont générés localement et ignorés par Git. Le paquet vérifié le 1 octobre 2026 est disponible dans `native/track-content-desktop/dist-native-20261001-r5/TrackContentDesktop-0.1.0/` et son archive dans `native/track-content-desktop/dist-native-20261001-r5/TrackContentDesktop-0.1.0.zip`. L’archive (680 434 823 octets, SHA-256 `365D04DF1C39CDEACA996102B59A983F8727E44C6C3A445FCC7E9CD9ED6891AB`) passe 7-Zip : 47 581 fichiers, 4 295 dossiers, 1 901 369 521 octets décompressés. Le manifeste vérifie 16 fichiers critiques, dont les adaptateurs CapCut natifs. Le smoke test r5 installe dans un profil LOCALAPPDATA isole, demarre le processus GUI depuis un dossier hors depot et confirme la creation de track-content.db, les 18 modules, les 2 pages stickman, les 76 scripts, l’audit/plan CapCut et l’aperçu de création Dossiers en lecture seule sur des fixtures, l’export MP4 stickman décodé par FFmpeg, le précontrôle HyperFrames sans réseau, puis la désinstallation en conservant les données. Le test d’installation distinct vérifie le raccourci du menu Démarrer, la mise à jour et la désinstallation. Ce contrôle reste limité au compte Windows courant, demarre le processus GUI et confirme la creation de la base locale, sans inspection visuelle, et ne valide pas les parcours métier complets des 18 outils, l’import d’un vrai profil navigateur, un rendu HyperFrames complet ni les opérations sur copies réelles CapCut/Audacity. Les corrections rencontrées : appel `tasklist.exe` via `System32` avec délai étendu pour le contrôle CapCut; caractère accentué du compteur Dossiers généré par code Unicode explicite dans Windows PowerShell 5.1.
