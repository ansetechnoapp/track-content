# Audit Release et prérequis du paquet Windows natif

Date : 2026-10-01

## Faits observés

- Le binaire Rust `track-content-desktop.exe` compile en profil Release. Le catalogue CLI annonce les 18 modules et les deux pages stickman.
- Le catalogue distingue désormais les modules CapCut et Motion comme portages partiels : 8 commandes allowlistées sont associées à CapCut et 3 à Motion, mais leurs éditeurs métier ne sont pas complets. Paroles/transcription, pipeline Audacity et vectorisation n’ont pas encore d’adaptateur natif.
- Le catalogue des scripts agents valide 53 scripts, 5 raccourcis et 57 commandes pnpm.
- Les tests actuels couvrent 60 tests Rust et 8 tests ciblés du cockpit/résultats. Ils ne constituent pas les validations complètes de livraison décrites dans la demande.
- L’arborescence ne contient pas les runtimes attendus sous `runtime/` ni le package HyperFrames 0.8.41 et Chrome Headless Shell décrits dans `runtime-requirements.json`.
- Node, FFmpeg/FFprobe et Audacity existent sur ce poste via des installations/raccourcis utilisateur. Les interpréteurs Python détectés se trouvent dans des environnements du dépôt (3.13.5 pour inaSpeechSegmenter, 3.14.0 pour d’autres outils); aucun runtime de distribution autonome n’est présent dans le paquet natif.

## Ajustement effectué

Les statuts CapCut et Motion dans `src/tool_catalog.rs`, la matrice `docs/tool-parity.md` et le guide du binaire décrivent maintenant les seules commandes allowlistées présentes et les écrans métier qui restent à raccorder. Un test Rust verrouille ces statuts et confirme que les modules en attente ne sont pas présentés comme exécutables.

## Vérifications réalisées

- `cargo build --release -j 4 --manifest-path native/track-content-desktop/Cargo.toml` : réussi; un avertissement signale deux méthodes de stockage inutilisées.
- `cargo test -j 4 --manifest-path native/track-content-desktop/Cargo.toml` : 60 réussis, 0 échec.
- `pnpm exec node --test tests/tools-cockpit-contract.test.mjs tests/tool-artifact-catalog.test.mjs` : 8 réussis, 0 échec.
- `pnpm run scripts:doctor` : catalogue valide, 53 scripts, 5 raccourcis et 57 commandes pnpm.
- Les requêtes CLI Release `tools`, `tool capcut`, `tool motion`, `tool speech`, `tool audio` et `tool vectorize` renvoient les 18 modules, les deux pages de référence et les statuts attendus.

## Limites et prévention

Aucun installateur ni paquet autonome n’a été produit : les moteurs requis ne sont pas rassemblés et les modules ne sont pas tous au niveau de parité demandé. Avant une prochaine tentative d’empaquetage, fournir des runtimes redistribuables et hors dépôt, puis vérifier le démarrage depuis une installation propre. Ne pas assimiler des raccourcis génériques du registre à la parité d’un écran métier, et ne déclarer la migration terminée qu’après validation de la matrice complète, de l’import et d’un flux CapCut sur copie.

## Mise à jour — runtime de préparation au paquet

- Un runtime de préparation séparé du dépôt a été assemblé sous `%LOCALAPPDATA%\TrackContentDesktopBuild\runtime-20261001-1a0f689faa102222299` pour éprouver le packager sur le PC cible.
- Il contient Node 22.23.3, Bun 1.3.5, FFmpeg/FFprobe n8.1.2, Python embarqué 3.14.8, VTracer 0.6.15, Pillow 12.0.0, HyperFrames 0.8.41 et Chrome Headless Shell 152.0.7977.30. L’archive Python a été comparée à son SHA-256 publié avant extraction.
- Les commandes de version/import ont toutes réussi depuis ce runtime. Le runner HyperFrames résout son entrée, Chrome et FFmpeg dans ce dossier; une analyse des fichiers n’a trouvé aucun point de réanalyse Windows. Taille constatée : 1 051,8 Mio sur 6 567 fichiers.
- Le package HyperFrames vient du magasin pnpm déjà présent sur le poste; Chrome était déjà en cache local. Aucun compte payant, carte ou service cloud n’a été utilisé.
- Le runtime de préparation n’est pas le dossier distribué `native/track-content-desktop/runtime/`; le packager complet reste à exécuter. Le paquet ne sera pas installé comme version finale tant que la matrice métier, l’import et le flux complet ne sont pas validés.

## Mise à jour — paquet de contrôle et installation isolée

- Un paquet de contrôle `0.1.0` a été assemblé hors dépôt à partir du runtime autonome. Le ZIP final de contrôle contient 47 637 fichiers (1 878 422 852 octets décompressés; 684 276 207 octets compressés) et `7z t` confirme `Everything is Ok`.
- Les dix empreintes du manifeste correspondent. Le binaire depuis le dossier distribué renvoie les 18 modules et les deux pages de référence; aucun module n’a le statut complet.
- L’installation a été testée sous `%LOCALAPPDATA%\TrackContentDesktopBuild\install-smoke-20261001-1a0f6a`, sans raccourci global. Depuis le binaire installé, `scripts list` renvoie 68 scripts grâce au Node embarqué, sans dépôt ni pnpm.
- La désinstallation de ce profil a retiré les fichiers d’application et conservé `%LOCALAPPDATA%\TrackContentDesktopBuild\install-smoke-20261001-1a0f6a\TrackContent\Desktop\agent-script-runs`.
- Le premier essai a montré que `Copy-Item -Recurse` avait copié environ 0,49 Gio en huit à neuf minutes. L’installateur utilise désormais Robocopy; `test-installers.ps1` passe encore. L’installation Robocopy du paquet complet a réussi.
- Un dossier temporaire de la copie interrompue est resté dans le profil isolé: la revue automatique a refusé sa suppression récursive hors workspace malgré le contrôle de confinement. Il ne contient que la copie partielle du paquet et ne se trouve pas dans le LocalAppData réel de Track Content.

## Limites qui bloquent la livraison

Cette archive ne constitue pas le logiciel complet demandé. La fenêtre GUI n’a pas été ouverte en test, la matrice reste partielle pour les 18 modules, les imports D1/navigateur et les rendus/copies CapCut sur brouillon restent à valider. Ne pas présenter ni installer cette archive comme version finale.
