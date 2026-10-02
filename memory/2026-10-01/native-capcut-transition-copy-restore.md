# Restauration des transitions CapCut sur une copie native

## Contexte

Le 1er octobre 2026, la validation du module CapCut natif devait couvrir les écritures de transitions sur une copie isolée d’un brouillon réel. CapCut Desktop était fermé. Le brouillon choisi était `2`, avec 40 raccords et des miroirs synchronisés.

## Symptôme observé

L’action `remove-all` a retiré 71 références et 71 matériaux de transition sur la copie, créé une sauvegarde et un rapport, puis l’action `restore` a renvoyé une erreur. L’inspection suivante montrait pourtant que la copie avait été restaurée avec ses 71 transitions.

## Cause confirmée

- Le service Node exigeait `payload.ok === true` pour tout adaptateur Python. `capcut_split.py restore` réussit avec le contrat `operation: "restore"` et les empreintes `timeline_fingerprint_after` / `timeline_fingerprint_restored`, sans champ `ok`; le service signalait donc un échec après l’écriture.
- Le Python embarqué est isolé et n’inclut pas le dossier `tools/` dans `sys.path`. `capcut_split.py`, lancé directement pour la restauration, ne trouvait pas `capcut_adapters.py`. Le script de transitions ajoutait déjà son dossier avant d’importer `capcut_split.py`.
- La vérification du résultat de restauration devait aussi comparer la sauvegarde sélectionnée et ses empreintes, puis exposer l’empreinte confirmée dans le résumé Desktop.

## Résolution

- `tools/capcut-control-native-service.mjs` accepte désormais les réponses `operation: "restore"` seulement pour cette opération, confirme la sauvegarde exacte et exige l’égalité des empreintes restaurées.
- Le résumé de résultat utilise `timeline_fingerprint_restored`.
- `tools/capcut_split.py` ajoute son dossier à `sys.path` avant l’import de `capcut_adapters`.
- Les tests couvrent le contrat de réponse et vérifient que le Python autonome peut charger l’interface CLI de `capcut_split.py`.

## Prévention

Chaque adaptateur Python doit être validé selon son propre contrat structuré; ne pas supposer qu’ils renvoient tous `{ok: true}`. Pour une mutation CapCut, vérifier la sauvegarde exacte, le rapport, les empreintes après écriture et l’identité des miroirs avant d’inscrire l’opération Desktop. Tester les actions d’écriture sur une copie sous le verrou `capcut-write`.

## Validation

- `node --test tests/capcut-control-native-service.test.mjs` : 4 tests réussis.
- `native/track-content-desktop/runtime/python/python.exe tests/capcut_split_test.py` : 10 tests réussis.
- Parcours `plan → remove-all → plan restore → restore` exécuté sur la copie `%TEMP%\TrackContentDesktop-CapCutCopy-6mBRR7`, avec un bail partagé de 512 Mio / 1 thread et les verrous `capcut-write` et `project-write`.
- La copie est passée de 71 références/matériaux à zéro, puis a retrouvé ses 71 références, ses 71 matériaux, ses 40 raccords, ses deux pistes vidéo de 41 segments et des miroirs synchronisés.
- Les empreintes SHA-256 de `draft_content.json`, `draft_info.json` et `template-2.tmp` de la copie restaurée correspondent à celles de la source. La source a gardé les mêmes empreintes avant et après le parcours.
- Le reçu de restauration a une empreinte SHA-256 et une taille vérifiées; `resultSummary.restoredFingerprint` correspond aux empreintes avant/après signalées par l’adaptateur.

## Limites / risques

La base Desktop temporaire utilisée pour ce test contenait le triplet exact `projectId` / `draftId` / titre repris de `project/Index.md`; le profil Desktop actif n’avait pas encore importé cette liaison. Le test valide ainsi la résolution et les écritures sur une copie CapCut, mais pas le parcours d’import natif ni une action exécutée depuis la fenêtre egui. L’ajout d’une transition n’a pas été tenté, car le cache local ne contenait aucune des transitions gratuites déclarées. La GUI Release, l’installateur courant et la parité complète des 18 modules restent à vérifier.
