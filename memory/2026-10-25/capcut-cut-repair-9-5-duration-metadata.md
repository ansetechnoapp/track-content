# Réparation des coupes CapCut 9.5 et synchronisation des durées

## Contexte

Vérification des découpes du repost du projet `00000012` (« Expérience avec une bouteille Mirinda »). Le brouillon CapCut est en version 9.5.0, schéma 360000, 30 i/s. Les repères à appliquer étaient `00:17.300` pour le passage éponge/ballon et `01:50.000` pour séparer la pochette de la bouteille Mirinda; deux plages déjà supprimées devaient rester absentes.

## Symptôme observé

La première application du manifeste a modifié les quatre miroirs de timeline, puis le contrôle final a refusé la durée relue dans l’inventaire. L’opération a déclenché sa restauration avant d’être considérée comme terminée.

## Cause confirmée

Le contrôle CapCut calcule la durée du brouillon avec `draft_meta_info.tm_duration` et avec la durée correspondante du brouillon dans `root_meta_info.all_draft_store`. La première version du réparateur n’actualisait que la timeline; ses miroirs étaient donc cohérents, mais les métadonnées conservaient l’ancienne durée. La validation finale a correctement détecté cet état incomplet.

## Résolution

Le script enregistré `tools/capcut-cut-repair.mjs` a été corrigé pour inclure les deux fichiers de métadonnées dans la sauvegarde, mettre à jour leurs durées lors de la même opération que les quatre miroirs de timeline et restaurer l’ensemble si une validation échoue. Le manifeste `project/00000012/production/capcut-cut-repair.json` porte la durée appliquée attendue et les identifiants exacts du projet et du brouillon. L’application a ensuite réussi via le gestionnaire de scripts et l’adaptateur dédié à CapCut 9.5.

## Prévention

- Pour les projets CapCut 9.5, utiliser le manifeste enregistré et l’adaptateur `capcut-windows-9.5-cut-repair`; ne pas contourner le gestionnaire pour écrire la timeline.
- Toute modification de durée doit synchroniser les quatre miroirs de timeline, `draft_meta_info.tm_duration` et l’entrée correspondante de `root_meta_info.all_draft_store`.
- Garder la sauvegarde et la vérification post-écriture avant de déclarer l’application réussie. Un précontrôle répété doit rester sans écriture si le résultat est déjà appliqué.

## Validation

- Après la première tentative rejetée, les quatre miroirs ont retrouvé leur SHA-256 initial `eadb166437c2a21b8983aded7c2d5178fa6ea16a69009d07b4ef561a619d3932`; l’inspection a confirmé `mirrors_in_sync: true`.
- Après correction du script, les quatre miroirs et les deux métadonnées ont été appliqués ensemble. La durée finale est 143,233332 s; l’inspection confirme `mirrors_in_sync: true`, aucune erreur de validation et 11 segments. Le précontrôle idempotent répond `already-applied` et `writePerformed: false`.
- L’audit du registre projet est synchronisé. Les 23 tests de l’adaptateur CapCut passent; les contrôles de syntaxe Node et de JSON sont réussis.

## Limites / risques

La vérification finale est structurelle et fondée sur l’analyse des images/timecodes existante; le projet n’a pas été rouvert et relu visuellement dans l’interface CapCut. Les deux plages supprimées demeurent retirées selon la décision de l’utilisateur.
