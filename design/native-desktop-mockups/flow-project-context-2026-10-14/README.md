# Contexte actif du navigateur Flow — 14 octobre 2026

**Statut :** maquette ciblée réalisée avant code; la correction est compilée. Elle change la représentation du projet actif dans le dock Navigateur sans changer les règles d’import.

![Le dock Flow reconnaît l’identité active et explique pourquoi les commandes restent désactivées](flow-project-context.png)

## Diagnostic code–capture

Les deux captures utilisateur jointes à la demande montrent le même état : **Une minute pour commencer** porte `ACTIF` dans Projets et apparaît dans le sélecteur du Studio, tandis que Flow affiche **Aucun projet sélectionné** et l’erreur **Sélectionne un projet actif avant l’import des médias.**

Le code confirme l’écart. Le shell transmet `shell.project_id` au navigateur, mais `media_import::project()` cherche ensuite l’identité seulement dans `Database::list_projects()`. La carte Flow affiche le résultat de cette recherche comme si elle était la seule source de projet. La sélection du Studio et la liste Projets lisent, elles, `project_registry`.

Le contrôle CLI de l’identité exacte `projet-3f424433-6d23-4ac7-8b78-56d34be295d7` indique `link_status: verified` et `native_business_available: false` : l’identité est synchronisée, mais les révisions et historiques métier ne sont pas importés dans Desktop. `pnpm run project:registry-audit` confirme la parité globale du registre. Le backend d’import exige une ligne de projet métier et une révision SQLite; l’import Flow ne doit donc pas être activé par simple lecture du registre.

`agent-control.mjs status` n’a trouvé aucune fenêtre ouverte pendant cette revue. Les captures utilisateur sont la référence visuelle de la demande; leur empreinte de build n’a pas pu être vérifiée. La maquette ci-dessus est un dessin déterministe, pas une capture du logiciel.

## Comportement ciblé

- Lire l’identité active depuis la projection du registre Desktop et afficher son titre exact dans **PROJET CIBLE**.
- Si les données métier correspondantes ne sont pas disponibles, conserver **Sélectionner les médias** et **Importer (0)** désactivés et afficher une explication neutre, sans erreur « aucun projet sélectionné ».
- Garder le parcours et les gardes actuels lorsque le projet métier existe et correspond exactement au titre et au `draftId` du registre.
- N’ajouter ni identité, ni révision, ni import automatique; l’import métier reste une action explicite dans **Importer les projets**.

## Correspondance visuelle

La maquette conserve le shell natif, l’onglet Navigateur, le panneau Flow, les libellés d’actions et la page `about:blank` des captures. Le seul changement d’état est l’affichage du titre actif suivi de la cause métier réelle. Les commandes restent désactivées dans ce cas. Aucun mouvement d’interface n’est ajouté.

## Revue après implémentation

Le code affiche le titre du registre dans la carte **PROJET CIBLE** et sa raison de blocage juste dessous. La garde `has_current_project_context()` exige que le projet métier, l’identité du registre et l’ID actif concordent sans erreur de lecture. Le chemin d’import existant reste disponible quand la ligne métier correspond exactement à l’identité canonique.

L’audit de suivi a corrigé deux transitions : une erreur de lecture invalide maintenant le contexte pour les nouveaux imports; un changement de projet pendant une opération occupée ou en attente conserve le contexte lié à cette opération afin de permettre sa reprise. Les actions de médias ne redeviennent actives qu’après confirmation d’un contexte qui correspond au nouvel ID actif.

Les 19 tests ciblés du module Flow passent. La comparaison source–maquette confirme le placement du titre, du message explicatif et des commandes désactivées. Le contrôle final a détecté une session ouverte qui a démarré avant ce build. Elle doit être relancée pour charger le nouveau code; aucune capture ne qualifie donc encore le rendu réel de ce binaire.

**Vérification du build audité :** `Build-AgentUpdate.mjs --diagnostics --activate` a réussi et activé le SHA-256 `bf782ead3aaff7065512fa4c983e3084d1f723d478418269395bcc1d0b07d80e` (`target/agent-updates/bf782ead3aaff7065512fa4c983e3084d1f723d478418269395bcc1d0b07d80e/track-content-desktop.exe`). `rustfmt --check` et `git diff --check` réussissent; le build ne rapporte que des avertissements non bloquants sur des méthodes/champ inutilisés et `main.rs` déclaré dans deux cibles.
