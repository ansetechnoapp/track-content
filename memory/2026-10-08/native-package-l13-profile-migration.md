# Profil Desktop — migration NativePrototype et smoke L13

**Statut au 8 octobre 2026 : L13 validé après reconstruction du paquet et smoke complet du ZIP; L14 reste à traiter.**

## Contexte

Track Content Desktop 0.1.0 migre son profil de `%LOCALAPPDATA%\TrackContent\Desktop` vers `%USERPROFILE%\.track-content\TrackContent\Desktop`. L13 vérifie que les bases héritées restent accessibles après cette évolution et que les garanties se retrouvent dans le paquet Windows.

## Symptôme observé

Le smoke sur le paquet a créé une base NativePrototype isolée contenant `migration_marker='legacy-prototype'`, puis a lancé `projects list 0 100`. La commande a réussi et a créé la base au profil Desktop de `%USERPROFILE%`, mais la table `migration_marker` n’y était pas présente. La base source restait lisible et inchangée.

## Cause confirmée

`list_native_projects`, `show_native_project` et `print_agent_context` demandaient d’abord `registry_read_synchronization()`, puis ouvraient SQLite avec `Database::open()`. La synchronisation démarre le `ScriptBridge`; ses services peuvent créer une nouvelle base Desktop. Comme la migration quitte dès que la destination existe, l’ouverture ultérieure ne copie alors plus la base NativePrototype. La reproduction a confirmé l’état source avec marqueur, l’absence de la table dans la destination et le succès de la commande CLI.

La revue a ensuite trouvé un second chemin de production : `DossierStore::discover()` construisait le chemin du profil Desktop, puis les commandes d’import ouvraient directement la base via `Database::open_at()`. Cette variante respecte le chemin explicitement fourni et ne recherche pas la source héritée dans `%LOCALAPPDATA%`; elle pouvait donc créer une destination vide avant `Database::open()`. Les commandes Dossiers utilisaient le même point d’entrée `discover()`, ce qui permet de fermer ce contournement au niveau commun.

## Résolution engagée

`sync_registry()` appelle maintenant `Database::open()` avant de démarrer le `ScriptBridge`, puis ferme cette première connexion. La migration s’exécute ainsi avant les effets de bord de la synchronisation, y compris pour les routes `projects sync`, `projects list`, `projects show` et les lectures Dossiers qui synchronisent le registre.

`DossierStore::discover()` ouvre et ferme également `Database::open()` avant de retourner le store. Les helpers Dossiers peuvent ensuite appeler `Database::open_at()` sur le profil Desktop sans empêcher la migration préalable. Le smoke lance `dossiers import-preview` et `dossiers import-apply` avec des profils distincts et une source `project/` synthétique. L’aperçu doit atteindre l’erreur contrôlée « absent de SQLite Desktop »; l’application CLI doit atteindre le garde réel « import désactivé dans le registre canonique » avant la validation de source. Pour les deux commandes, le test vérifie le marqueur dans la destination migrée et le hash source inchangé.

La première reconstruction a aussi mis au jour un défaut de progression du builder : `build-desktop-package.mjs` passait `onWaiting`/`onAcquired`, alors que `runLocalCommand` attend `onResourceWaiting`/`onResourceAcquired`, et ne précisait pas `waitTimeoutMs`. L’attente silencieuse expirait donc sur la limite par défaut de 30 minutes. Le wrapper transmet maintenant les callbacks attendus et une attente de trois heures, alignée sur son délai de build.

## Prévention retenue

Dans ce projet, toute ouverture par chemin injecté doit être précédée de l’ouverture canonique `Database::open()` quand elle intervient dans un chemin de production. Cet ordre est placé dans les points d’entrée communs `sync_registry()` et `DossierStore::discover()`; `Database::open_at()` reste une primitive pour un profil explicite et les fixtures, pas un substitut à la migration depuis `%LOCALAPPDATA%`. Cette décision est consignée dans [les méthodes de réforme Rust](../../native/track-content-desktop/docs/rust-quality-reform.md).

## Recherche des pratiques de garde de processus

| Source | Recommandation vérifiable | Application et limite dans ce projet |
|---|---|---|
| [Microsoft — `Win32_Process`](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-process) | `ExecutablePath` est en lecture seule et fournit le chemin de l’exécutable du processus; la propriété porte le qualificatif `SeDebugPrivilege`. | Le contrôle des installateurs compare les chemins des processus à la racine d’installation afin de couvrir l’application et ses enfants, sans bloquer un homonyme lancé ailleurs. Un chemin absent reste une limite documentée, car il ne démontre pas que le processus est extérieur à l’installation. |
| [Microsoft — `Get-CimInstance`](https://learn.microsoft.com/en-us/powershell/module/cimcmdlets/get-ciminstance?view=powershell-5.1) | La commande retourne un instantané des instances présentes; sans cible distante, elle utilise WMI local via COM. | Le contrôle de mise à jour est exécuté avant préparation puis avant remplacement. **Déduction :** une instance peut démarrer après le dernier instantané; la vérification réduit la fenêtre sans fournir une exclusion atomique. |
| [Microsoft — `about_CommonParameters`](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_commonparameters?view=powershell-5.1) | `-ErrorAction Stop` transforme une erreur non bloquante en erreur de script interceptable par `try/catch`. | Les scripts échouent avec diagnostic si l’inventaire CIM lui-même échoue, au lieu de poursuivre une suppression ou un remplacement sans contrôle. |
| [Microsoft — `Path.GetFullPath`](https://learn.microsoft.com/en-us/dotnet/api/system.io.path.getfullpath) | La méthode qualifie un chemin en chemin absolu; elle ne requiert pas que la cible existe. | La normalisation permet une comparaison textuelle insensible à la casse avec la racine et son séparateur final. **Déduction :** cette normalisation ne prouve pas l’identité physique d’un chemin qui passe par un alias ou une jonction. |

Le choix propre au projet est un précontrôle par chemin d’installation, avec échec fermé sur une erreur globale de CIM, deux contrôles pendant l’installation et un avant désinstallation. Les tests du dépôt couvrent refus et conservation des données pour une instance connue dans le dossier; les cas de chemin absent, d’alias et de course de lancement restent des limites à considérer séparément.

## Validation

- Le smoke du paquet antérieur à la correction a reproduit l’échec décrit ci-dessus.
- Le test ciblé `node --test packaging/test-build-desktop-package.test.mjs` passe : 8/8. Il couvre maintenant les callbacks et la limite d’attente du wrapper.
- Le parseur Windows PowerShell analyse le script runtime modifié sans erreur. Deux revues indépendantes confirment les appelants de production de `DossierStore::discover()`, le dispatch des commandes et la correction de l’assertion `import-apply`, qui est refusée par le garde de registre canonique avant la vérification d’identité.
- `rustfmt --edition 2024 --check` passe sur `dossiers.rs` et `agent_cli/projects.rs`. `cargo fmt --check` global échoue sur des écarts préexistants dans d’autres fichiers Rust (dont `browser_cdp.rs`, `desktop_data.rs`, `main.rs` et `project_registry_sync.rs`); aucun reformatage général n’a été appliqué.
- `git diff --check` passe sur l’état de travail; Git n’émet que ses avertissements de conversion LF vers CRLF.
- La première reconstruction compilait un staging créé avant l’ajout du préflight dans `DossierStore::discover()`; elle ne validait donc que le correctif de `sync_registry()`. Elle s’est arrêtée pendant l’archivage. Le ZIP partiel (147 849 216 octets) et le staging obsolète restent sous `native/track-content-desktop/dist-native-2026-10-08-l13-final/`; ils ont été conservés. Le paquet `l13-verified`, commencé avant les corrections de migration, ne sert pas à valider ces changements.
- Le smoke intermédiaire a expiré parce que son enveloppe temporaire réservait 3 072 Mio/1 thread alors que le test Whisper imbriqué demande 6 144 Mio/2 threads et `heavy-render`. Le wrapper de smoke a ensuite réservé le budget maximal requis; aucun seuil du scheduler ni budget de production n’a été abaissé.
- Le build final depuis les sources actuelles a réussi dans `native/track-content-desktop/dist-native-2026-10-08-l13-final-audited-20261008/`. Cargo Release a réussi; le manifeste vérifie 137 empreintes critiques, les points d’entrée exposent 99 scripts et hachent 41 fichiers, aucun point de réanalyse n’a été trouvé et le contrôle CRC 7-Zip a réussi. Le [ZIP final](../../native/track-content-desktop/dist-native-2026-10-08-l13-final-audited-20261008/TrackContentDesktop-0.1.0.zip) fait 687 046 769 octets; SHA-256 `80C6F28305C1147A688126D80DCB05C6B4B8ABB732A1B76A5268F91D2C35F223`.
- Le smoke complet lancé sur ce ZIP exact a terminé avec le code 0. Il a vérifié l’installation et la désinstallation dans `%TEMP%`, la conservation des données, les deux modes de démarrage GUI et les chemins Desktop, la CLI 18/2, 95 scripts exposés sur 99 (quatre écritures CapCut sans liaison canonique restent masquées), les 41 points d’entrée hachés, les imports D1 sur fixtures, les migrations `projects list`, `dossiers import-preview` et `dossiers import-apply`, le refus Dossiers sans mutation, les flux CapCut synthétiques, et le précontrôle HyperFrames prêt. Le test embarqué a vérifié les empreintes des deux modèles Whisper/VAD, leur chargement CPU et l’intégrité du WAV synthétique. Le profil temporaire a été supprimé après succès.
- Les cinq suites ciblées Node (`agent-script-manager-contract`, `hyperframes-native-runner`, `native-tts-runner`, `capcut-caption-native-runner`, `native-script-bridge-policy`) ont passé 50/50 avant le build. Le parseur Windows PowerShell ne relève aucune erreur de syntaxe dans les scripts de build et de smoke.
- Après le smoke, le scheduler n’a plus de bail actif; le processus de build, le smoke et le runner temporaire ont été arrêtés ou retirés. Aucun changement n’a été ajouté au staging Git ni commis.

## Limites et risques

Les profils réels, projets CapCut utilisateur, qualité de transcription sur une voix réelle, parcours GUI Speech, rendu visuel de l’application et pic mémoire Whisper n’ont pas été testés. Les fixtures, WAV et profils étaient temporaires; le test confirme l’intégrité des deux modèles et leur chargement, pas la qualité de reconnaissance ni le pic mémoire. Le helper conserve la base source; aucune fusion de bases n’est prévue. Les artefacts partiels de la première reconstruction n’ont pas été supprimés.
