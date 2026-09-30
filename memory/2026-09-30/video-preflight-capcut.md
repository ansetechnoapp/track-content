# Préflight vidéo et alignement CapCut — 30 septembre 2026

## Contexte

Après la centralisation des scripts, le préflight complet a été lancé pour vérifier les commandes et l’état du projet avant un usage vidéo.

Décision permanente de l’utilisateur confirmée après l’audit : Kdenlive est interdit; CapCut reste l’éditeur actuel. Ne rien installer, vérifier, proposer ou développer autour de Kdenlive. Si une décision future oriente le projet vers Kdenlive, retirer alors toutes ses références, commandes, scripts et intégrations du dépôt.

## Symptôme observé

- `pnpm run scripts:preflight` échouait à l’étape d’audit Studio/CapCut parce que l’API locale Track Content n’était pas démarrée. Le message initial de `fetch` était générique.
- Le préflight vidéo indépendant trouvait Node.js, Python et FFmpeg, mais `tools/check-video-tools.ps1` échouait parce que Kdenlive manquait et proposait de l’installer.

## Cause confirmée

- L’outil de contrôle vidéo conservait un ancien prérequis Kdenlive malgré la consigne active : CapCut est le seul éditeur du projet; FFmpeg sert aux conversions et contrôles techniques.
- Le gestionnaire de dossiers lit l’inventaire Studio et CapCut via leurs API locales. La pile supervisée `pnpm run dev` n’était pas active lors du premier lancement.

## Résolution

- Retrait de Kdenlive du contrôle obligatoire et de la commande d’installation `video:setup-kdenlive` de `package.json`.
- Ajout du contrôle de `ffprobe` avec FFmpeg; mise à jour de la description du registre agent et des guides actifs. Le guide d’outils décrit maintenant CapCut comme éditeur final unique.
- `tools/project-dossier-manager.mjs` transforme maintenant une erreur réseau en consigne indiquant le service local concerné et la commande `pnpm run dev`.
- Démarrage de la pile par son orchestrateur, audit terminé, puis arrêt propre de la pile démarrée pour cette vérification.
- L’audit du registre a aussi révélé des commandes génériques déjà présentes dans `package.json`, mais absentes du catalogue agent. Ajout des précontrôles et opérations explicites CapCut `split` / `remove`, ainsi que du nettoyage audio `voice:polish`.
- Ajout du type d’entrée `choice` dans le contrat et l’interface du gestionnaire agent : les paramètres fermés s’affichent en listes déroulantes et le registre refuse les valeurs inconnues.

## Prévention

- Le préflight vidéo ne doit exiger que les outils nécessaires au flux Track Content : runtimes, FFmpeg/FFprobe, OTIO et adaptateurs CapCut.
- Si l’audit des dossiers indique que Track Content ou CapCut local est inaccessible, démarrer la pile supervisée avec `pnpm run dev`, puis relancer `pnpm run scripts:preflight`.
- Ne pas supprimer ni contourner les gardes d’identité des dossiers pour résoudre un problème de connexion.

## Validation

- `pnpm run scripts:doctor` : 28 scripts agent, 4 alias rapides et 44 commandes `pnpm`, catalogue cohérent.
- `pnpm run video:check` : FFmpeg, FFprobe et OTIO détectés; aucun autre éditeur requis.
- `pnpm run scripts:video-preflight` : runtimes, outils vidéo et adaptateurs CapCut terminés avec succès.
- `pnpm run project:dossiers -- audit` : 7 dossiers, 7 projets Studio, 25 brouillons CapCut, `errors: []`, prochain identifiant `00000008`.
- `pnpm run scripts:preflight` : workflow complet terminé avec succès, en lecture seule pour les dossiers et brouillons.
- `pnpm run typecheck` et ESLint ciblé : réussis; test du contrat du gestionnaire : 3/3 réussis.
- Le plan de `audio.voice-polish`, `capcut.split-preflight` et `capcut.remove-apply` produit les arguments attendus. Une valeur de choix invalide pour la voix est rejetée avant exécution.
- Après l’arrêt propre de la pile, un audit hors ligne a nommé l’endpoint CapCut indisponible et indiqué `pnpm run dev` comme action de reprise.

## Limites

Aucun média n’a été rendu et aucun brouillon CapCut n’a été modifié par les nouvelles commandes; leurs précontrôles et plans ont été vérifiés sans lancer d’opération d’écriture. Le premier démarrage de Vinext a pris du temps pour réoptimiser les dépendances; une fois disponible, l’audit a réussi.
