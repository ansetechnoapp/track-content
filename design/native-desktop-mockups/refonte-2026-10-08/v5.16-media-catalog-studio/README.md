# v5.16 — Registre média et classification

La page de classification est organisée comme un registre de travail : contexte du projet, résumé dérivé, workflow conservateur, sauvegarde/révision, recherche et filtres, catalogue, historique et inspection CapCut. Cette hiérarchie remplace l’écran projectless doublonné et la longue pile de contrôles. La garde de projet a une composition autonome.

![Catalogue actif vide sur la fixture synthétique](native/media-active-empty-catalog.png)

![Garde sans projet actif](native/media-needs-project.png)

Voir la [comparaison code–capture–maquette](implementation-notes.md) et le [manifeste de captures](../observations/build-current/module-media-current-v516-manifest.json).

Les deux captures viennent du build natif actuel. L’état actif est uniquement `gui-fixture`, révision 1, draft synthétique lié et catalogue vide; zéro opération, run, tâche, média ou import. Les nombres et l’état vide sont observés. La désactivation proposée de `Enregistrer la révision locale` quand aucune modification n’est en attente est explicitement documentée. Les fiches médias peuplées restent non observées et ne sont pas simulées. Les pages métier React `/tools` restent exclues; shell natif Outils web/WebView2/docks inclus.
