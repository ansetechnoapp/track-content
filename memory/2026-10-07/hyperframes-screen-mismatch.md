# Confusion entre démo Web et rendu projet HyperFrames

## Contexte

Le 7 octobre 2026, l’utilisateur a fourni deux captures Track Content pendant la demande d’un aperçu vidéo du projet `00000002`, `La discipline bat la motivation`.

## Symptôme observé

- La capture Outils web montrait le lecteur intitulé « Prototype HyperFrames », avec la vidéo générique « Démo HyperFrames locale », un aperçu de référence de 10 secondes et un message rouge indiquant que la sauvegarde durable était indisponible.
- La capture de l’atelier natif montrait le projet actif exact, la qualité « Aperçu rapide » et « Aucun rendu enregistré pour ce projet ».
- La réponse précédente avait demandé de chercher « Précontrôler et afficher le plan » et une case de confirmation directement dans l’écran HyperFrames, alors que ces contrôles n’y apparaissaient pas.

## Causes confirmées

- Dans `app/components/hyperframes-workspace.tsx`, la vidéo de référence provient de `/demos/hyperframes-lab.mp4`; ses commandes rendent `work/hyperframes-lab`. Le service `tools/hyperframes-render-service.mjs` confirme ce répertoire fixe. Cette page Web est un banc de démo, pas le rendu de `project/00000002/production/hyperframes`.
- Dans `native/track-content-desktop/src/app.rs`, l’écran HyperFrames affichait les scripts allowlistés comme sélecteurs. Leur clic mettait à jour l’action sélectionnée mais n’ouvrait pas le formulaire `script_module_screen`, qui contient « Précontrôler et afficher le plan », la confirmation et le lancement.
- La réponse avait transféré les libellés de l’écran **Scripts agents** à l’écran **HyperFrames** sans vérifier où le clic menait réellement.
- Le journal Desktop récupéré par `operations show` prouve que les deux tentatives suivantes ont échoué avant le rendu : `2026-10-06T23:29:31Z` (679 ms) et `2026-10-07T00:00:16Z` (672 ms). Le précontrôle bloquait HyperFrames, le patch de polices hors ligne et Chromium; aucun téléchargement ni fichier vidéo n’a été lancé.
- Le précontrôle direct antérieur n’avait pas repris les variables de `script_bridge.rs`. En mode développement, le pont passe `TRACK_CONTENT_DESKTOP_RUNTIME_DIR=<racine du dépôt>\runtime`, tandis que le runtime vérifié est sous `native/track-content-desktop/runtime`. `resolveRuntime` prenait toute valeur non vide avant de vérifier qu’elle contenait le paquet HyperFrames; il écartait donc le runtime présent. Sans cette variable, le même script choisissait bien le runtime local et annonçait à tort un état « prêt » pour le chemin du Desktop.

## Résolution

- Les sélecteurs HyperFrames natifs sont maintenant de vrais boutons; cliquer sur l’un ouvre l’onglet **Scripts agents** au formulaire de cette action. Le texte précise qu’aucun traitement ne démarre depuis les boutons de sélection et que le rendu attend un précontrôle et une confirmation Desktop.
- La page Web étiquette maintenant le média, le rendu et les téléchargements comme une démo générique indépendante du projet actif; elle indique que le rendu du projet se fait dans le module natif.
- Ajout d’une règle de prévention dans `AGENTS.md` : vérifier l’écran et son parcours précis avant de donner un chemin de clic, distinguer capture, code et observation live.
- `tools/hyperframes-native-runner.mjs` choisit maintenant un runtime configuré seulement s’il contient le paquet HyperFrames; sinon, il reprend le runtime empaqueté du dépôt. Un test de régression couvre précisément le chemin Desktop de développement périmé. Aucun moteur n’a été téléchargé et aucun rendu n’a été déclenché.
- `AGENTS.md` demande maintenant de reproduire l’environnement injecté par `script_bridge.rs` lors d’un précontrôle, pour que la validation porte sur le même moteur et les mêmes chemins que l’exécution Desktop.

## Prévention

- Ne jamais décrire un écran voisin comme s’il s’agissait de l’écran montré par l’utilisateur.
- Pour une vidéo de projet, distinguer le média de démonstration (`work/hyperframes-lab`) de la composition canonique (`project/<id>/production/hyperframes`).
- Ne pas prétendre que l’interface modifiée est visible avant d’avoir reconstruit et observé la bonne fenêtre. Une capture fournie n’établit que l’état visible au moment de sa prise.
- Un rendu HyperFrames demeure soumis à une confirmation Desktop récente; l’approbation antérieure de la narration ne vaut pas approbation du rendu visuel.

## Validation réalisée

- `pnpm run project:registry-audit` : 7 dossiers, 7 projets Desktop, 7 projets Studio; état synchronisé.
- `operations show` confirme les deux échecs et leur cause détaillée; les durées de 679/672 ms montrent que le rendu n’avait pas commencé.
- `node --test tests/hyperframes-native-runner.test.mjs` : 6 tests réussis, dont le cas d’un `TRACK_CONTENT_DESKTOP_RUNTIME_DIR` périmé.
- Le précontrôle du projet exact (`projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952`, qualité `preview`) relancé avec les variables Desktop reproduites renvoie `ready: true`, sans blocage : HyperFrames 0.8.41, patch de polices hors ligne, Chromium, FFmpeg, H.264, bibliothèque, composition, destination et piste audio présents.
- Le gestionnaire partagé a exécuté `hyperframes.preflight` sous `agent-run-0aea5a1f-cca8-4281-999a-dd473f1dd1e5` avec `status: completed`; la session locale Desktop était vérifiée et l’API `/api/agent-scripts` a retourné ce même run sous son propriétaire Desktop. Le résultat `ready: true` est donc consultable dans l’historique partagé.
- `pnpm run project:registry-audit` : 7 dossiers, 7 projets Desktop, 7 projets Studio; état synchronisé.
- `pnpm run typecheck` : réussi.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml` : réussi sous l’ordonnanceur partagé; cinq avertissements `dead_code` préexistants.
- La capture native de l’utilisateur indique qu’aucun rendu n’était enregistré au moment de la capture. Aucun rendu MP4 n’a été lancé ici.

## Limites

- Le correctif JS est validé avec l’environnement de lancement Desktop, mais une nouvelle exécution du gestionnaire et le rendu réel n’ont pas encore été observés dans la fenêtre. Le parcours doit produire une nouvelle confirmation Desktop pour la tentative corrigée.
- Le message de sauvegarde durable indisponible dans la capture Web n’a pas été diagnostiqué comme panne serveur active. La page Web reste une démo générique et ne doit pas servir à rendre la composition du projet `00000002`.
