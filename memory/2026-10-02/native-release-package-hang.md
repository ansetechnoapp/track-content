# Assemblage du paquet natif r14 interrompu

## Contexte

Le 2 octobre 2026, après l’ajout des actions communes de consultation/export des résultats, tentative de produire un paquet Windows depuis `native/track-content-desktop/packaging/Build-DesktopPackage.ps1`, sortie isolée `dist-native-20261002-r14`.

## Symptôme observé

`pnpm install --offline --frozen-lockfile` a terminé sur 653 paquets sans téléchargement. La compilation Cargo Release a terminé après 7 min 38 s. Ensuite, l’assembleur n’a créé ni `desktop-package.json`, ni archive, ni dossier de paquet final, et n’a plus montré d’activité observable pendant plusieurs minutes. Le compteur d’entrées/sorties du processus PowerShell est resté stable. La cause précise n’est pas confirmée.

## Résolution / état

- Interruption de l’assembleur r14, sans modification du runtime ou des données utilisateur.
- Validation séparée du binaire Release : le test CLI des artefacts passe 1/1 dans un profil `LOCALAPPDATA` temporaire; il couvre l’isolation du projet, le texte Unicode, l’export, la collision, l’empreinte altérée, le nettoyage de la copie invalide et le catalogue.
- L’étape d’installation et la validation de l’archive n’ont pas eu lieu.
- Le staging de build et son fichier de verrou restent dans `native/track-content-desktop/dist-native-20261002-r14/`.

## Prévention

Avant une nouvelle tentative de packaging, isoler l’étape où l’assembleur s’arrête et ajouter une progression bornée afin de différencier copie du binaire, hachage des fichiers critiques, parcours des liens et création ZIP. Ne pas réutiliser une sortie partielle avant inspection.

## Validation

- Binaire Release compilé.
- `TRACK_DESKTOP_TEST_BINARY=<binaire Release> node --test native/track-content-desktop/tests/artifact-cli.test.mjs` : 1/1.
- Aucun installateur/ZIP r14 vérifié; ne pas annoncer le paquet prêt.

## Limites

La revue automatique a refusé le nettoyage du staging temporaire avec le seul motif `blocked by policy`; aucun détail supplémentaire n’a été fourni. Le staging est conservé. Aucun import réel, test visuel GUI ou brouillon CapCut réel n’a été utilisé.

## Mise à jour — paquet repris depuis le staging

- Après l’interruption, copie simple du binaire Release dans le staging; copie terminée en une seconde. Les 29 fichiers critiques du manifeste étaient présents. Les 29 SHA-256 ont été calculés et revalidés.
- Le contrôle de réanalyse du packager s’est terminé en 5,7 secondes sans lien. L’arrêt initial demeure d’origine inconnue; ces observations n’établissent pas une cause.
- L’archive a été créée avec `tar.exe` depuis ce staging, puis contrôlée par 7-Zip : `Everything is Ok`, 47 600 fichiers, 4 296 dossiers, 1 904 333 420 octets décompressés. ZIP : 681 190 028 octets, SHA-256 `AD49F2A73BBFD23A53BD0BA1502EBA8181A660AEF1621D524DA0C149EB86AAD7`.
- `test-runtime-package.ps1` s’est terminé avec code 0 : installation par utilisateur en profil temporaire, lancement GUI/base hors dépôt, CLI 18 modules/2 pages/81 scripts, vérifications d’actions natives synthétiques, désinstallation et données temporaires préservées.
- Le test des commandes `artifacts text/export` a aussi passé 1/1 sur le binaire Release du staging.
- `test-installers.ps1` passe : raccourci, installation, paquet altéré refusé, mise à jour, désinstallation et données préservées. `git diff --check` passe; seuls les avertissements LF/CRLF habituels sont affichés.
- Le staging reste présent après le refus de nettoyage; l’archive à utiliser se trouve dans son dossier parent. Aucune GUI n’a été inspectée visuellement et les 18 modules restent loin de la parité complète.
- Le script d’assemblage source a reçu des jalons de progression et libère son objet Process Cargo; une vérification de syntaxe PowerShell passe. Ce script modifié n’a pas encore effectué une construction complète; l’archive r14 a été créée depuis le staging de l’exécution précédente.
