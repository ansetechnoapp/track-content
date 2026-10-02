# Snapshot d’installation Track Content Desktop 0.1.0 — r9

## Contexte

Le 1 octobre 2026, assemblage et validation d’un paquet Windows par utilisateur qui inclut la progression, l’annulation et la reprise de l’import Dossiers natif.

## Symptôme observé

Les importations de productions volumineuses pouvaient immobiliser l’interface et ne proposaient ni progression en octets ni annulation. Après la correction source, le paquet r8 ne la contenait pas.

## Cause confirmée

Le traitement Dossiers précédent suivait seulement ses étapes asynchrones; il ne contrôlait pas l’annulation dans l’énumération/hachage/copie et ne rapportait pas l’avancement par octet.

## Résolution

- r9 a été assemblé dans un `OutputRoot` isolé après la fin du build Release déjà détenteur du verrou du dossier de sortie.
- L’archive a passé `7z.exe t` : 680 682 307 octets, 47 588 fichiers, 4 295 dossiers, 1 902 178 879 octets décompressés; SHA-256 `6CDE03FD8CC0FF44D3AFDD7043EABDCADE06347CD83575EBCAD5D9D949AF18F4`.
- `test-runtime-package.ps1` s’est terminé avec code 0 en profil `LOCALAPPDATA` temporaire : démarrage GUI et SQLite hors dépôt, CLI 18 modules/2 pages stickman/79 scripts, services voix/CapCut/Dossiers, fixtures de plan CapCut et création/reprise Dossiers, décodage FFmpeg stickman, HyperFrames hors réseau et données conservées après désinstallation.
- `test-installers.ps1` s’est terminé avec code 0 : raccourci, installation, rejet d’un paquet altéré, mise à jour et désinstallation sans supprimer les données.
- Le test Rust `dossier_import_cancellation_cleans_pending_copy_and_can_resume_idempotently` couvre annulation pendant un transfert, suppression de `.pending`, source intacte, reprise et reçu idempotent. La suite complète rapportée pour ces sources est 98 réussis, 0 échec, 1 ignoré; `scripts:doctor` et `git diff --check` passent.

## Prévention

Garder un seul assembleur par dossier de sortie. Traiter le smoke d’installation et le contrôle CRC comme des validations distinctes du test métier. Reconstruire le paquet après tout changement du code de l’import et ne jamais annoncer la parité des outils sur la base du seul catalogue CLI.

## Limites / risques

La fenêtre egui n’a pas été inspectée visuellement; le test installé n’annule pas un import depuis la GUI. La parité totale des 18 modules et les opérations réelles CapCut/Audacity restent à valider, donc `/tools` reste actif.
