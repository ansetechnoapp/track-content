# Itération 2 — menu, onglets et rail d’icônes

**Statut :** exploration visuelle antérieure à retravailler; le retour utilisateur demande une meilleure présentation. Aucun accord final sur son style. Aucun changement au code natif.  
**Source de l’image :** capture fournie par l’utilisateur de l’accueil existant, retouchée par génération d’image.  
**Résultat :** [02-shell-menus-onglets-brouillon.png](02-shell-menus-onglets-brouillon.png)

## Décisions de présentation demandées

Les couleurs, la typographie, la densité et les cartes de cette image ne sont pas des choix confirmés. Garder les éléments de shell demandés ci-dessous et utiliser [`interface-ui-ux-reference.md`](../../native/track-content-desktop/docs/interface-ui-ux-reference.md) pour retravailler la présentation.

- Barre de menu en haut avec les seuls intitulés visibles `File`, `Edit`, `View`, `Help`. Les menus restent fermés et leur contenu/commandes n’est pas défini par cette maquette.
- Barre d’onglets sous le menu, avec des vues déjà présentes : `Accueil agents` (active), `Projets et import`, `Nouvelle production`. Les onglets montrent un état actif et un contrôle de fermeture. Aucun bouton `+` n’est ajouté.
- Rail d’icônes limité à trois destinations : `Accueil`, `Projet`, `Paramètres`. Dans cette image, `Accueil` est actif.
- Conserver à côté du rail la navigation textuelle existante et ses modules, pour ne perdre aucun écran déjà accessible. Ne pas créer une liste de fichiers récents, de tâches, ni un panneau avec de nouvelles données.

## Logique d’onglets à discuter

Chaque onglet représente un écran déjà implémenté et, lorsqu’il est pertinent, le contexte `projectId` correspondant. Cliquer une destination textuelle ouvre son écran dans un onglet ou revient à son onglet déjà ouvert; sélectionner un onglet restaure l’écran et son contexte. Le contrôle `×` ferme un onglet. Les règles pour fermer le dernier onglet, garder un formulaire non sauvegardé et distinguer deux onglets du même écran avec des projets différents doivent être décidées avant l’implémentation; la maquette seule ne les résout pas.

## Écran Paramètres

L’icône `Paramètres` est présente car elle est demandée. L’application native actuelle n’a pas de destination Paramètres documentée : cette maquette ne dessine donc ni sa page, ni ses réglages, ni ses comportements. Son contenu reste à définir avant de le développer.

## Contenu métier conservé

La capture garde l’accueil actuel et l’état diagnostic synthétique : `Diagnostic natif — Fixture synthétique`, `projectId gui-fixture`, `draftId CapCut GUI-FIXTURE-DRAFT`, aucun plan, zéro exécution et aucun échec. Les cinq raccourcis, les descriptions des modules et les liens Stickman sont repris de l’existant.

## Exclusions

Aucun chat IA, aucune icône supplémentaire dans le rail, aucune commande de menu inventée, aucun nouveau module ou écran métier, aucune liste de fichiers récents, aucun éditeur de timeline et aucun navigateur. La barre de menu est une proposition de shell; son contenu fonctionnel n’est pas simulé.
