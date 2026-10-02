# Intégrité du registre des scripts agents dans le paquet Desktop

## Faits observés

- Le registre contient 83 scripts et référence 32 fichiers locaux exécutables ou utilisés comme points d’entrée.
- Dans le paquet r22, les 32 fichiers étaient présents, mais seuls 9 figuraient dans le manifeste SHA-256; 23 n’étaient donc pas protégés contre une modification accidentelle.
- L’omission venait d’une liste manuelle des fichiers critiques qui n’incluait pas tous les entrypoints du registre.

## Cause et résolution

Le packager appelle `agent-script-package-audit.mjs --paths`, ajoute les chemins découverts et l’auditeur au manifeste, puis exécute `--verify` sur le staging. Le smoke installé exécute le même audit depuis le dossier temporaire et compare le nombre de scripts avec le catalogue de la CLI. Cette liste reste dérivée du registre au lieu d’être maintenue à la main.

## Prévention

Tout script ajouté au registre dont un point d’entrée local appartient à `tools/` ou `native/track-content-desktop/` sera automatiquement attendu dans le paquet et couvert par son empreinte. L’échec du staging ou du smoke bloque la validation si le fichier manque, n’est pas haché ou ne correspond pas au SHA-256.

## Validation réalisée

- `Build-DesktopPackage.ps1` et `test-runtime-package.ps1` passent l’analyse syntaxique PowerShell.
- Le paquet r23 vérifie 83 scripts et 32/32 fichiers présents et hachés dans le staging puis depuis l’installation.
- Le smoke runtime, `test-installers.ps1` et `7z t` passent; l’archive contient 47 603 fichiers.
- Les scripts CapCut sont exercés uniquement avec des fixtures; aucun brouillon utilisateur n’a été ouvert ou modifié.

## Limites restantes

L’audit garantit la présence et l’intégrité des points d’entrée, pas la parité fonctionnelle des scripts ni l’achèvement de la migration des 18 modules. L’interface native reste à inspecter visuellement.
