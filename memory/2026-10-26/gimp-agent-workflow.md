# Workflow agent de retouche d’image GIMP — 2026-10-26

## Contexte

L’utilisateur a demandé une méthode recherchée et durable pour que les agents comprennent le brief de chaque projet, automatisent GIMP et donnent aux images générées une finition propre à la scène. Une consigne antérieure exige déjà le passage dans GIMP avant chaque opération ImageMagick.

## Symptôme observé

Le dépôt ne proposait pas de runner GIMP générique. Le script de composition du projet `00000013` appliquait auparavant ImageMagick directement aux images sources et construisait la planche sans reçu de préparation GIMP.

## Cause confirmée

GIMP 3 documente le mode batch headless et Script-Fu. Le rapport local du 13 septembre 2026 avait qualifié GIMP 3.2.6/Script-Fu, mais relevait des avertissements de greffons Python liés à libpango/PyGObject. Le diagnostic de cette tâche ne détecte aucun binaire GIMP actif sur la machine; le traitement réel ne peut donc pas être déclaré exécuté ici.

## Résolution

- Skill `.agents/skills/gimp-image-treatment/` : lecture obligatoire du contexte, lecture visuelle des images, intention par beat, éléments à préserver et revue avant ImageMagick.
- Runner `tools/gimp-image-treatment.mjs` et registre agent : manifeste limité, préflight en lecture seule, Script-Fu batch GIMP 3, XCF modifiable, PNG lossless et rapport SHA-256. Les interventions sont des couches de lumière/atmosphère paramétrées par image; les captures, graphiques, cartes, documents, logos et textes restent sans retouche décorative.
- L’exemple de manifeste et le guide sont dans `tools/video-production/`.
- `project/00000013/production/compose-storyboard.ps1` n’accepte désormais que les dérivés PNG attestés par un rapport GIMP 3 dont les empreintes source/export concordent et dont la revue visuelle est approuvée.
- Le scan des appels runtime ImageMagick sous `tools/` et `project/` ne trouve que les deux usages de ce script de storyboard, désormais protégés par le prérequis GIMP.
- Les signatures et appels sont alignés sur le [manuel GIMP 3](https://docs.gimp.org/3.0/en/gimp-fire-up.html), le [guide développeur Script-Fu](https://developer.gimp.org/resource/script-fu/scriptfu-tools/) et le [guide de migration PDB v3](https://developer.gimp.org/resource/script-fu/porting_scriptfu_scripts/).

## Prévention

Lire `Info.md`, `plan.md`, le storyboard et les prompts pertinents; inscrire les documents réellement lus et le rôle de chaque image. Créer une signature propre à chaque scène, ne pas recycler les paramètres d’effet, garder les originaux, ouvrir GIMP une seule fois par lot, puis vérifier les fichiers exportés et faire la comparaison visuelle. Ne pas lancer ImageMagick sans rapport GIMP et revue approuvée. Si GIMP ou Script-Fu n’est pas disponible, arrêter.

## Validation

L’audit du dépôt confirme le point d’entrée Script-Fu batch dans GIMP 3, les commandes et la règle de provenance. `node --check tools/gimp-image-treatment.mjs` et `node --check tools/agent-script-registry.mjs` passent; les JSON du manifeste d’exemple et de `package.json` se parsèrent; le registre affiche les deux actions GIMP; le parseur PowerShell accepte `compose-storyboard.ps1`. Aucun test applicatif, lot GIMP ni composition ImageMagick n’ont été exécutés. GIMP n’étant pas détecté dans l’installation active, son Script-Fu n’a pas été exécuté ici.

## Limites / risques

La composition Script-Fu n’a pas encore été exécutée avec l’installation GIMP active de cette machine, car aucun exécutable n’est détecté. Le rendu esthétique reste soumis à l’inspection par l’agent; le rapport technique seul n’autorise pas ImageMagick.
