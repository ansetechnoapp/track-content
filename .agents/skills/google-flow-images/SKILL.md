---
name: google-flow-images
description: Générer, modifier et récupérer des images Google Flow dans le navigateur CEF de Track Content. Utiliser pour les images générées par modèle et pour diagnostiquer ce parcours; les prompts, références et résultats restent liés au projet exact.
metadata:
  source: track-content-repo
---

# Images Google Flow dans Track Content

Appliquer la [règle propriétaire de génération d’images](../../../memory/agents/03-video-capcut-medias.md#génération-dimages--google-flow-obligatoire), le budget du fichier 02 et le [contrat navigateur](../../../native/track-content-desktop/docs/agent-first/live-control.md#contrôle-général-du-navigateur). Lire le [guide opérationnel](../../../native/track-content-desktop/docs/google-flow-images.md) pour les commandes et les étapes à qualifier.

## Préparer et observer

1. Reprendre le brief et les validations existantes. Pour une production, lire `project/AGENTS.md`, `project/Index.md` et auditer le registre avant d’utiliser son identité.
2. L’orchestrateur réserve l’opération de la session Flow à un seul agent. Déléguer la rédaction ou la critique sans déléguer des clics concurrents.
3. Si Desktop ou CEF est arrêté (`running: false` ou `manual_browser`), démarrer/basculer automatiquement CEF en mode piloté avec :
   `track-content-desktop.exe browser ensure --url https://labs.google/fx/tools/flow --session Personnel`
   (ou `node native/track-content-desktop/agent-control.mjs browser-ensure https://labs.google/fx/tools/flow --browser-profile Personnel`).
   Lire `agent-control.mjs status`; vérifier fenêtre, profil **Personnel** ou profil demandé, projet Track Content et état CEF. Réutiliser la session existante. Le compte connecté dans Chrome externe ou Codex ne qualifie pas celle du logiciel.
4. Après une connexion terminée explicitement par l’utilisateur, reprendre le mode piloté puis redécouvrir `targets chrome_sites`. Exécuter `flow-inspect <target_id> --browser-profile Personnel --output <nouveau.json>`.
5. Lire l’URL/titre du projet Flow et les commandes visibles. Une sélection Pompéi dans Track Content peut coexister avec un ancien projet Flow de forêt : écrire la correspondance exacte avant de générer.

## Générer avec contrôle

Pour une demande groupée, lire [Lots jusqu’à 24 images](references/batch-prompts.md) et préparer le prompt avec `flow-batch-plan` (ou `flow-batch-plan --from-routing <routing.json>` pour conserver automatiquement `beat_mappings`). Le nombre demandé doit être rapproché des sorties réellement obtenues.

- Les deux parcours Flow sont **Agent** et **génération standard Image**. Relire l’interface courante; les modèles et libellés changent. Préférer le parcours standard pour contrôler une image précise; employer Agent lorsqu’une tâche de variantes ou d’édition le justifie.
- Avant d’envoyer : vérifier mode Image, modèle affiché, ratio, nombre de sorties, références effectivement attachées, crédits/coût, prompt exact et absence de génération précédente en cours. Pour une qualification, une seule sortie suffit. Garder la confirmation Flow avant génération activée.
- Rédiger un prompt concret : composition, sujet, action/pose, environnement, éclairage, palette, style, cadrage, ratio et exclusions utiles. Pour une continuité, joindre les images de référence validées et nommer leurs rôles; un nom de personnage dans le texte seul ne garantit pas sa conservation.
- Remplir l’éditeur observé avec les entrées CDP publiques. Relire le texte réellement présent avant l’envoi. Cliquer un contrôle unique décrit par l’observation récente; en cas de plusieurs correspondances, observer le panneau/ancêtre au lieu de prendre le premier.
- Réutiliser `flow-ui.mjs` pour le clic par entrée souris et la saisie protégée; le [guide](../../../native/track-content-desktop/docs/google-flow-images.md) montre le bail d’ordonnanceur et l’appel depuis une page CEF vérifiée. Un clic DOM sans effet visible n’est pas une soumission réussie.
- Une demande de connexion/vérification stoppe le pilotage. Une limite de crédits stoppe la génération. Un timeout après envoi est un état incertain : inspecter la galerie et le travail en cours avant de retenter. Aucune boucle de clics automatique.

## Récupérer et relire

Observer les sorties terminées, ouvrir l’image exacte puis utiliser son téléchargement natif. Exécuter `node native/track-content-desktop/agent-control.mjs flow-collect <collect.json>` pour valider format/dimensions/SHA-256, ranger l'image dans `medias/<folderId>/02_generations/flow_images/`, écrire le reçu `project/<folderId>/production/flow-jobs/<job_id>.receipt.json` et émettre le manifeste `script-visual-agent-import.v1`. Comparer le résultat au prompt et aux références : anatomie, objets, texte accidentel, continuité, cadrage et artefacts.

Conserver le prompt envoyé, modèle/ratio/sorties observés, URL du projet Flow, identifiant de média s’il est visible, dates, crédits avant/après quand exposés, fichier/hash et décision de revue. Déposer les propositions dans le Studio du bon projet. Ne marquer comme éprouvées que les étapes réellement exécutées; les tests synthétiques du probe ne prouvent pas la génération connectée.
