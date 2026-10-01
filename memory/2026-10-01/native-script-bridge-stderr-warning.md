# Pont natif des scripts : avertissements stderr

## Contexte

Le 1er octobre 2026, le smoke test du paquet Windows 0.1.0 exécutait `scripts list` après une installation sous un `LOCALAPPDATA` isolé.

## Symptôme observé

La commande quittait avec le code 2 et ne renvoyait pas le catalogue. `stderr` contenait l’avertissement Node `ExperimentalWarning: SQLite is an experimental feature and might change at any time`.

## Cause confirmée

`native/track-content-desktop/src/script_bridge.rs` convertissait chaque ligne du flux `stderr` du processus Node en réponse de protocole `{ "id": "bridge.error" }`. `ScriptBridge::request` retournait alors immédiatement l’avertissement comme une erreur, avant la réponse JSON valide de `scripts list`.

## Résolution

Le pont draine maintenant `stderr` comme un journal séparé, conserve seulement une queue bornée des diagnostics, et ne renvoie ces lignes qu’en complément si le processus Node se termine avec un code non nul. Les réponses JSON du pont restent l’unique canal des erreurs de commande. Le harnais `packaging/test-runtime-package.ps1` affiche la sortie de `scripts list` en cas d’échec et exécute le CLI depuis un dossier temporaire extérieur au dépôt.

## Prévention

Ne jamais interpréter une sortie arbitraire de `stderr` comme une réponse d’erreur de protocole. Se fier aux réponses JSON corrélées et au code de sortie du processus; garder les journaux de diagnostic distincts. Le smoke test doit installer le paquet dans un profil isolé et appeler le binaire depuis un répertoire extérieur au dépôt.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 85 tests réussis, 1 ignoré, sur la version ayant produit le paquet.
- Tests Node ciblés du runner/service CapCut et du pont natif : 12/12 réussis.
- `pnpm run scripts:doctor` : 76 scripts, 5 raccourcis, 60 commandes pnpm, catalogue valide.
- `packaging/test-installers.ps1` : installation, mise à jour, rejet d’une empreinte altérée et conservation des données réussis.
- `packaging/test-runtime-package.ps1` sur `dist-native-20261001/TrackContentDesktop-0.1.0` : installation isolée, CLI 18/2 et 76 scripts depuis un dossier extérieur au dépôt, plan de transitions CapCut sur une fixture, export stickman décodé par FFmpeg, précontrôle et vérification HyperFrames sans réseau, désinstallation sans perte des données.
- `7z.exe t -tzip -mmt=2` valide l’archive copiée dans `dist-native-20261001` : 47 579 fichiers et 4 296 dossiers (`Everything is Ok`). Le contrôle est effectué sur le même compte avec un `LOCALAPPDATA` substitué et `-SkipShortcut`; il ne valide ni un nouveau compte Windows, ni la fenêtre egui, ni les écritures sur un brouillon CapCut réel.

## Limites

Les modules `/tools` restent partiels et la livraison complète n’est pas validée. `dist/TrackContentDesktop-0.1.0.zip` est un ancien artefact; le paquet testé est dans `dist-native-20261001/`. `rustfmt` n’est pas installé, donc `cargo fmt --check` n’a pas été exécuté.

## Mise à jour — lancement Cargo dans le build PowerShell

La capture de stderr de Cargo avec `2>&1` faisait traiter son texte normal « Compiling… » comme une erreur fatale par Windows PowerShell. `Build-DesktopPackage.ps1` lance désormais Cargo avec `Start-Process`, deux fichiers de diagnostic séparés et un contrôle explicite du code de sortie; il supprime ces journaux après une compilation réussie. Le parseur PowerShell, le build Release, l’installation/smoke test du paquet et l’intégrité 7-Zip ont ensuite réussi.
