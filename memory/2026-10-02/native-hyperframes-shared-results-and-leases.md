# HyperFrames : résultats natifs et baux partagés

## Faits observés

- Le module HyperFrames ouvrait les MP4/WebM hors Desktop et lisait les rapports synchroniquement, sans le contrôle SHA-256 des actions partagées. Son historique s’arrêtait à six opérations et transformait une durée absente en zéro.
- `registerResourceProcess` ne consultait que le contexte AsyncLocalStorage. Un runner Node lancé par le registre hérite de l’environnement du bail, mais pas de ce contexte : les processus qu’il lançait n’étaient donc pas inscrits.
- Les budgets hérités étaient comparés au JSON d’environnement, sans recouper le budget persistant. Un bail manquant pouvait être ignoré pendant l’inscription d’un enfant.
- Le worker Rust lisait les baux exclusivement dans `installation/work/resource-scheduler`; le pont des scripts Desktop utilise les données utilisateur. Ces chemins pouvaient désigner deux ordonnanceurs différents.

## Causes confirmées

Deux implémentations de lecture des résultats et de résolution du scheduler avaient divergé. Le contexte Node local était pris à tort comme unique autorité pour les descendants, alors qu’un nouveau processus ne partage pas AsyncLocalStorage. L’environnement seul ne prouvait pas une réservation active.

## Résolution appliquée

- HyperFrames utilise `module_artifact_actions` et le lecteur vidéo partagé : consultation/copie UTF-8 limitée à 4 Mio, SHA-256, copie par blocs sans écrasement et travail en arrière-plan. Les sorties restent filtrées par `projectId` et module. L’historique affiche toutes les opérations du projet et distingue une durée inconnue.
- L’inscription des enfants utilise le bail actif ou hérité et refuse une référence invalide ou absente du disque. L’adoption d’un bail recoupe le budget réel puis transmet ce budget persistant, et non un budget gonflé dans l’environnement.
- `resourceLeaseEnvironment` transmet le dossier canonique du scheduler. `verifyResourceLease` vérifie l’identité, le budget, les verrous et la présence d’un processus enregistré encore vivant. HyperFrames l’utilise avant le rendu; le nombre de workers est borné par les threads réellement accordés.
- Le superviseur Rust utilise les données Desktop utilisateur et le worker applique la même priorité de résolution que Node : override explicite, données Desktop, puis ancien emplacement de développement.
- Le manifeste du paquet couvre aussi `resource-scheduler.mjs`, `local-process.mjs` et le test de rendu installé. `test-runtime-package.ps1` teste un plan Rust de lecture CSV et sa reprise; `-RenderHyperFrames` ajoute le rendu réel hors réseau, le contrôle des fichiers et l’annulation.

## Prévention

- Toujours recouper les baux hérités avec le disque et transmettre leur dossier canonique.
- Un échec d’inscription d’un enfant doit arrêter son lancement, pas laisser continuer un calcul non suivi.
- Réutiliser les lecteurs/actions partagés dans chaque module; ne pas relire les médias ou rapports sur le fil egui.
- Les tests de rendu en profil isolé appellent le moteur sous bail; ils ne fabriquent pas de confirmation humaine et ne valent pas un parcours GUI approuvé.
- Ne pas annoncer une mesure du pic RAM ou une parité complète sur la base des empreintes et du smoke d’installation.

## Validation

- Rust : 118 réussis, 0 échec, 1 test D1 local ignoré par défaut.
- Node ciblé : 28 réussis (contrats du registre, Voix sur copies synthétiques, Dossiers, précontrôle HyperFrames et héritage des baux). Les huit tests HyperFrames/baux ont été rejoués après le dernier ajustement : 8/8.
- ESLint ciblé et `scripts:doctor` passent : 83 scripts agents, 5 raccourcis, 65 commandes pnpm.
- r29 existait avant l’assemblage de cette tranche et n’a pas été modifié. L’assemblage r30 a été arrêté par l’agent après un dernier correctif du plafond de workers; son staging est conservé. r31 est assemblé et son ZIP passe 7-Zip : 681 302 664 octets, SHA-256 `567D50ED7573497CFC2641499A7D5DC3F3DEE236003E4CFF97C862C0CFF8621C`, 62 fichiers critiques.
- Après correction du harness Windows PowerShell (BOM et lecture UTF-8 des journaux), installation dans un nouveau profil depuis le ZIP extrait et vérifié, démarrage GUI/SQLite, CLI 18/2/83, 32 points d’entrée, worker CSV et rejeu, fixtures CapCut et désinstallation conservant les données passent avec code 0. Le vrai rendu installé produit MP4/WebM 1080×1920 de la durée attendue, décodables et empreintés avec le rapport; trois processus sont enregistrés dans le bail. Le test ne relève aucune tentative `fetch`.
- L’annulation par marqueur préexistant passe. Un test renforcé d’annulation pendant le moteur actif révèle ensuite une transaction laissée par le moteur r31 : voir `native-hyperframes-active-cancellation.md` pour la cause et le correctif, inclus dans l’assemblage r32 en cours.
- Contrôle visuel GUI, validation des 18 modules et mesures RAM/CPU restent à faire.

## Limites

La migration demandée reste inachevée : les 18 modules ne sont pas tous portés ni validés, et `/tools` reste actif. Aucun dossier ou brouillon CapCut utilisateur n’a été modifié par cette tranche. Les tests ci-dessus ne mesurent pas de pic RAM/CPU et n’inspectent pas visuellement les boutons egui.
