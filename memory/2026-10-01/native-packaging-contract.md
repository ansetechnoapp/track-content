# Contrat d’installation Windows par utilisateur — Track Content Desktop — 1 octobre 2026

## Faits observés

- La demande de migration exige une installation Windows par utilisateur, sans administration, avec données conservées après désinstallation.
- Le dépôt contient les contrats runtime HyperFrames et Vectorize, mais aucun dossier runtime complet ni installateur livré.
- L’assembleur a besoin de Node, Bun, FFmpeg/H.264, FFprobe, Python avec VTracer/Pillow, HyperFrames 0.8.41, Chrome Headless Shell et les dépendances Remotion/SVGO.
- Sur ce poste, Node et FFmpeg/FFprobe existent globalement, mais ce n’est pas un runtime autonome. Python 3.14 possède Pillow et n’importe pas VTracer. Aucun outil Inno Setup, NSIS ou WiX n’a été trouvé.

## Résolution appliquée

- Ajout de `native/track-content-desktop/packaging/Build-DesktopPackage.ps1`: il refuse un runtime absent/incomplet, interdit le réseau pour l’installation pnpm hors ligne, contrôle les dépendances, l’espace disque, la réserve mémoire et le budget de compilation avant de produire une archive.
- Ajout de l’installation par utilisateur dans `%LOCALAPPDATA%\Programs\Track Content Desktop`, d’un remplacement via dossier temporaire et d’un manifeste d’empreintes SHA-256.
- Ajout d’une désinstallation qui retire le binaire et le raccourci du menu Démarrer en laissant `%LOCALAPPDATA%\TrackContent\Desktop` intact.
- Ajout du test de packaging avec paquet factice, couvrant installation, mise à jour, rejet d’un binaire altéré, désinstallation et préservation des données.

## Validation

- `native/track-content-desktop/packaging/test-installers.ps1` : installation, mise à jour et désinstallation réussies dans un LocalAppData temporaire sous Windows PowerShell 5.1 et PowerShell 7; les données persistent et une empreinte incorrecte est refusée.
- L’assembleur lancé avec le runtime par défaut s’arrête avant la compilation et avant de créer un paquet : le dossier `native/track-content-desktop/runtime` est absent.
- Ce test simulé ne prouve pas une installation sur un compte Windows isolé. Le binaire release, l’archive complète et les moteurs dans un runtime livré ne sont pas validés.

## Prévention

- Ne jamais substituer les outils globaux au runtime du paquet; ils ne prouvent pas l’autonomie de l’installation.
- Ne pas produire une archive si un moteur déclaré manque. L’assembleur ne télécharge pas de dépendances et n’installe rien au lancement.
- Garder les données utilisateur hors du dossier programme pour qu’une mise à jour ou une désinstallation ne les efface pas.

## Suite requise

- Constituer sans dépense un dossier runtime complet et compatible, puis exécuter l’assembleur hors ligne.
- Vérifier l’archive sur un compte Windows isolé, avec lancement de l’application, dépendances manquantes, import des données, arrêt/reprise et désinstallation.
- Valider ensuite le flux complet des modules; ce contrat de packaging ne fait pas passer la matrice de parité au vert.
