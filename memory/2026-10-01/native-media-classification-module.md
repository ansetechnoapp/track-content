# Classification média native — 1 octobre 2026

## Faits observés

- Le catalogue web v4 vit dans `ContentProductionProject.media` et combine les assets du projet, les médias workflow, les artefacts d’outils et l’inventaire CapCut.
- SQLite Desktop conserve les projets sous forme de révisions `project_revisions.content_json`; une sauvegarde de projet jusque-là n’était pas exposée au module Classification média natif.
- La classification du projet est calculée depuis les segments par média. Le résumé ne doit pas redevenir une valeur globale modifiable.
- Le rapport d’inspection CapCut allowlisté de Variations visuelles contient le catalogue vidéo public, et vérifie déjà `projectId`, `draftId` lié et l’égalité exacte des titres avant son enregistrement.

## Cause confirmée

- Le module Classification média natif était seulement inventorié. Il n’avait ni écran métier, ni fonctions natives de taxonomie, ni lecture/écriture du catalogue dans les révisions locales, ni contrats CLI dédiés.
- Réécrire les médias d’un document complet sans contrôle de révision risquerait d’écraser un import concurrent ou une modification d’un autre écran.

## Résolution

- Ajouté `native/track-content-desktop/src/media.rs` : réconciliation des médias `assets`, `workflow.media`, `media_assets`, artefacts vidéo/audio/image et rapport CapCut; résumé origine par enregistrement et projet; exigences de workflow; validation des segments, traitements, IDs et lignées; héritage des segments et du pipeline à la création d’un dérivé.
- Ajouté un écran egui de filtres origine/classement/détail/surface/traitement, édition des segments d’origine, ajout/réordonnancement/suppression de traitements, création de dérivés, affichage du workflow adaptatif, copie JSON et sauvegarde explicite.
- L’import CapCut reste une lecture en deux actions : inspection allowlistée depuis le module, puis ajout explicite du rapport. Aucune modification d’un brouillon n’est faite par Classification média.
- Les modifications de catalogue ajoutent une révision immuable du projet avec comparaison de `expected_revision`, incrémentent le champ `revision` du document et son `updatedAt`. La révision et l’opération `media` sont enregistrées dans la même transaction; les erreurs de sauvegarde GUI sont aussi inscrites comme opérations d’échec si SQLite reste disponible.
- Une requête CLI dont le champ `media` est identique au catalogue persistant ne crée ni révision vide ni opération de sauvegarde.
- Ajouté la CLI fermée `media list`, `media validate` et `media save`, ainsi que `schemas/media-catalog-request.v1.schema.json`. Le payload porte `schema_version` et `expected_revision`; les commandes ne prennent pas de chaîne shell.
- Actualisés le catalogue partagé, le README et la matrice `docs/tool-parity.md`. L’état reste partiel jusqu’à l’essai sur copie CapCut et l’installateur autonome.

## Prévention

- Garder `media` comme champ du document révisionné; ne pas écrire une source concurrente dans Redux, IndexedDB ou une table autonome.
- Refuser une sauvegarde si la révision active n’est plus celle chargée; préserver en mémoire les modifications locales en conflit pour que l’utilisateur puisse les copier ou les résoudre.
- Recalculer la classification depuis `segments` et le workflow depuis les traitements; ne jamais accepter une classification globale comme source de vérité.
- N’importer l’inventaire CapCut qu’après inspection de la liaison unique exacte; conserver les écritures CapCut hors de ce module.
- Maintenir le statut « adaptateur natif partiel » tant que tous les cas de l’inventaire `/tools`, les opérations sur brouillon de copie et l’installation par utilisateur ne sont pas validés.

## Validation réalisée

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 47/47 tests réussis. Le test de stockage vérifie la création d’une révision immuable, l’incrément logique du document, la non-création d’une révision vide, l’annulation atomique sur conflit de journal et le refus d’une sauvegarde obsolète; les tests média vérifient le rapprochement, les classifications, les dérivés, les lignées et la sérialisation du résumé web.
- `pnpm test` : build web réussi; suite Node 450 réussites, 2 échecs, 1 test ignoré sur 453. Les deux seuls échecs sont les tests de création/clonage CapCut; le garde a refusé leurs écritures parce que CapCut est ouvert. Une seconde exécution sans autres échecs confirme que les brouillons sont restés protégés.
- `pnpm run scripts:doctor` : catalogue valide, 46 scripts agent, 5 raccourcis et 53 commandes pnpm.
- `node --check tools/capcut-frame-animation-native-runner.mjs` et lecture JSON du schéma CLI média : réussis.
- `git diff --check` : réussi; Git signale uniquement ses avertissements de normalisation LF/CRLF sur des fichiers modifiés du dépôt.
- Aucune importation réelle depuis CapCut ni écriture dans un brouillon n’a été exécutée.

## Limites

La GUI a besoin qu’un inspecteur CapCut soit exécuté avant l’import; les médias CapCut ne sont pas synchronisés en continu. Les opérations de génération des modules restent distinctes. Le paquet autonome Windows, le test sur compte sans dépôt, l’intégration complète des médias existants et la migration achevée de `/tools` restent à faire.
