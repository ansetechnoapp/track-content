# Conversion des légendes CapCut dans l’application native — 30 septembre 2026

## Contexte

Portage partiel du module `/tools?tool=reuse` vers Track Content Desktop après lecture de `memory/index.md` et du compte rendu `2026-09-26/pro-legends-auto-conversion-and-00000005.md`. Aucun brouillon CapCut réel n’a été ouvert ou modifié pendant cette intervention.

## Symptôme observé

Le catalogue natif décrivait la conversion, mais ne l’exposait pas au registre d’exécution. Le moteur partagé ne reconnaissait comme légendes sources que les matériaux de type `subtitle`, alors que l’historique du projet établit que CapCut peut garder les marqueurs Pro sur des matériaux `text`.

## Cause confirmée

Il manquait une commande Desktop fermée, la sauvegarde durable des miroirs avant l’écriture, le verrouillage du `draftId` sur la liaison du projet natif et l’enregistrement du résultat dans le registre SQLite. La détection par type seul ignorait les marqueurs Pro restés sur certains matériaux texte; après une réparation, elle pouvait aussi recompter les marqueurs altérés de la piste générée.

## Résolution

- Ajout de `tools/capcut-caption-native-runner.mjs` avec deux actions allowlistées : précontrôle en lecture seule et écriture. Avant conversion, le runner recalcule l’empreinte des miroirs, copie et vérifie chaque fichier dans `Desktop/backups/capcut`, refait le précontrôle, puis appelle le service idempotent. Le résultat JSON est gardé avec la sauvegarde.
- Déclaration des scripts `capcut.caption-conversion-preflight` et `capcut.caption-conversion-apply`. L’écriture exige une approbation Desktop récente associée au projet, au script et aux paramètres; l’appel direct sans reçu d’approbation est refusé.
- Le module natif lie l’entrée `draftId` à la liaison persistante exacte et refuse les titres Studio/CapCut divergents. La GUI affiche le précontrôle ou le rapport final, permet sa copie et l’ouverture du rapport/snapshot, puis enregistre atomiquement opération et artefact SQLite pour le `projectId` du run.
- Le service reconnait aussi les marqueurs de reconnaissance sur les matériaux `text`, sans prendre le texte ordinaire pour une légende; les pistes générées par Track Content sont exclues du recalcul de la signature source.
- Ajout du précontrôle au `package.json` et de la procédure Desktop au guide vidéo; mise à jour du catalogue et de la matrice de parité.

## Prévention

- Garder une action de précontrôle en lecture seule séparée de toute écriture CapCut.
- Exiger CapCut fermé, une liaison exacte, une sauvegarde vérifiée et la vérification des miroirs avant/après.
- Détecter les légendes Pro par leurs marqueurs aussi bien que par leur type, et exclure du calcul source la piste standard générée par Track Content.
- Enregistrer chaque décision d’écriture dans Desktop et lier le rapport à l’opération et au projet dans SQLite.

## Validation

- `cargo test` : 19 tests Rust réussis, y compris la liaison exacte des titres et du `draftId`.
- Tests Node ciblés du runner, du service CapCut et du pont agent : 34/34 réussis; le test couvre la sauvegarde miroir par miroir, les empreintes, l’absence d’écrasement et le refus d’écriture sans approbation Desktop.
- `node --check` du runner, du service, du registre, du gestionnaire et du pont : réussi.
- `pnpm run agent:scripts -- plan capcut.caption-conversion-preflight --input draftId=draft-123` : plan allowlisté et arguments résolus, sans exécution.
- `cargo run -- tool reuse` : catalogue natif et statut partiel affichés.
- `git diff --check` : réussi; Git émet seulement ses avertissements de conversion LF/CRLF sur des fichiers modifiés.

## Limites / risques

La GUI n’a pas encore été parcourue manuellement, aucune écriture CapCut n’a été testée sur une copie, et l’installateur Windows n’est toujours pas produit. La matrice complète des 18 modules et deux pages stickman n’est pas verte; ce portage reste partiel et ne constitue pas la livraison finale demandée.
