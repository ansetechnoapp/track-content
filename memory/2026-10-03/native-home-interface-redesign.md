# Refonte de l’accueil Track Content Desktop

> Le bloc « État initial au début de la refonte — historique » décrit la première tranche de refonte. Les compléments datés plus bas documentent les corrections et l’état courant; ne pas lire les constats historiques comme une description du code actuel.

## État initial au début de la refonte — historique

### Faits observés

- La maquette reçue montre un menu File / Edit / View / Help, des onglets pour des vues existantes, un rail Accueil / Projet / Paramètres, une navigation textuelle des modules et un accueil organisé autour du projet actif, des plans, des exécutions et des reprises.
- `src/app.rs` avait déjà un suivi réel des plans et des exécutions, mais l’accueil réaffichait aussi le catalogue complet des modules alors que la navigation latérale le rendait déjà accessible.
- Le prototype n’avait pas de menu supérieur, d’onglets ou de rail. `ui_theme.rs` ne définissait que les couleurs des états d’erreur, d’avertissement et de réussite.
- Le seul écran de diagnostic connu utilise `projectId=gui-fixture` et `draftId=GUI-FIXTURE-DRAFT`; ces données doivent apparaître comme démonstration.

### Cause confirmée

L’écran avait grandi par ajouts fonctionnels sans hiérarchie visuelle commune : les actions avaient un poids similaire, les modules étaient répétés sur l’accueil et dans la navigation, et les éléments de shell de la maquette n’étaient pas présents dans l’application native.

### Résolution appliquée

- Ajout d’un thème clair neutre, d’un accent bleu unique, d’états de boutons cohérents et de cartes à bord discret.
- Ajout de la barre File / Edit / View / Help, de trois onglets fermables liés aux vues Accueil, Projets et Nouvelle production, et du rail Accueil / Projet / Paramètres.
- Les onglets naviguent dans l’état global existant et ne créent pas de contextes projet indépendants. Les libellés du menu supérieur sont visuels; aucune commande de menu n’a été inventée.
- L’entrée Paramètres est visible mais désactivée avec une indication, car l’écran n’existe pas encore.
- L’accueil met le projet actif et l’action « Créer un plan agent » au premier plan, puis affiche les plans/tâches, exécutions récentes et erreurs chargées. Le catalogue reste dans le panneau latéral et sa recherche inclut les ressources Stickman.
- La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` est étiquetée « DÉMONSTRATION »; les autres projets restent affichés avec leur contexte réel.

### Prévention à conserver

- Garder les identifiants projet comme métadonnées secondaires et n’utiliser que les données du projectId actif.
- Ne pas afficher de mesures ou de statuts fictifs, ne pas dupliquer le catalogue des modules et ne pas présenter Paramètres comme disponible avant d’avoir un écran spécifié.
- Les onglets représentent des vues de l’application, pas plusieurs projets actifs en parallèle.

### Validation réalisée

Aucun test, build ou rendu GUI n’a été lancé pour cette modification. Le code a été relu statiquement; le rendu final et le comportement en fenêtre restent à examiner lors d’une demande de vérification.

## Audit complémentaire demandé le 3 octobre 2026

### Faits observés

- La référence `native/track-content-desktop/docs/interface-ui-ux-reference.md` avait mélangé l’état antérieur de la refonte et le code courant; elle a depuis été clarifiée et mise à jour après l’implémentation des menus et de Paramètres.
- Relecture statique de `src/app.rs` : le tableau de bord limite plans et opérations au `projectId` actif; la fixture n’est déclarée démonstration qu’avec la paire exacte `gui-fixture` / `GUI-FIXTURE-DRAFT`. Les onglets sont des destinations d’écran et partagent le projet global. Fichier / Modifier / Affichage / Aide ont des actions raccordées, Paramètres ouvre un écran actif, et `Effacer les recherches` vide maintenant huit champs.
- Une condition `screen == Screen::History` dans `navigate_to_primary` était inatteignable, car History n’est pas une destination primaire. Elle a été supprimée après le handoff Speech v2.

### Corrections et prévention

- La référence UI/UX distingue maintenant les descriptions historiques, le code courant et le rendu encore non validé; son prompt de maquette reprend les libellés français, les menus actifs et l’écran Paramètres sans inventer d’action.
- La branche inatteignable de `navigate_to_primary` a été supprimée après le handoff Speech v2.
- Conserver une distinction explicite entre captures de diagnostic antérieures, état courant du code et rendu réellement validé; ne pas présenter une étiquette de menu comme une commande fonctionnelle.

### Validation de l’audit

La référence et l’image liée ont été retrouvées; les affirmations périmées ont été recherchées de nouveau après correction. La revue statique confirme aussi les appels de navigation primaire et la suppression de la branche inatteignable. `git diff --check` ne relève pas d’espace fautif; Git signale seulement la conversion LF/CRLF habituelle. Aucun Cargo, build ou test Rust n’a été lancé pendant cet audit complémentaire; un test Rust ultérieur est documenté dans la tranche suivante. Le rendu final en fenêtre reste à vérifier.

## Complément du 3 octobre 2026 — menus et écran Paramètres

Les « faits observés » et la « cause confirmée » de cette tranche décrivent l’état initial avant son branchement. Les résolutions ci-dessous décrivent le code après branchement; le correctif final des deux champs de recherche est précisé séparément.

### Faits observés

- Le rail Paramètres et les menus supérieurs étaient des contrôles inactifs; plusieurs libellés du menu indiquaient des commandes qui n’existaient pas.
- `app_settings` et les helpers SQLite existaient déjà. La préférence de densité pouvait donc être persistée sans introduire de nouveau fichier de configuration.

### Cause confirmée

Le shell avait été maquetté avant que ses raccourcis soient reliés à des actions et avant qu’un contenu Paramètres soit défini. Le premier branchement de l’écran a aussi omis son rendu dans le `CentralPanel`; le `match` exhaustif détecte ce défaut à la compilation.

### Résolution appliquée

- Fichier ouvre les destinations Nouvelle production, Projets et import, Importer les projets et Quitter.
- Modifier copie les identifiants actifs ou efface les huit champs de recherche; Affichage navigue vers les vues déjà implémentées; Aide ouvre Paramètres.
- Paramètres permet Standard/Compact persisté, copie `projectId` et `draftId`, copie ou ouvre `%LOCALAPPDATA%\TrackContent\Desktop`, et affiche la version.
- Les erreurs d’écriture de la préférence gardent l’ancienne valeur active et sont montrées dans l’écran.
- La référence UI/UX et le présent compte rendu ont été mis à jour pour ne plus annoncer un menu statique ou un écran désactivé.

### Prévention

Ne rendre cliquable une destination de shell qu’avec une action concrète et testable; un écran non raccordé doit rester explicitement désactivé. Garder les préférences locales dans la base Desktop déjà autoritaire et ne pas modifier le projet actif depuis Paramètres.

### Validation réalisée

`rustfmt --check` et `git diff --check` ciblés passent. Un run antérieur de `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` a passé avec 170 tests réussis, 0 échec et 1 test D1 réel ignoré (opt-in). Ce run incluait le test SVG sur un chemin d’artefact validé et le refus d’une image externe; le dossier temporaire est nettoyé par RAII même en cas d’échec. Il précède le dernier ajout de `speech_search.clear()` et `comparison_media_search.clear()` à `Effacer les recherches`; ces deux lignes et le branchement courant ont été relus statiquement, mais le dernier état n’a pas été recompilé ni retesté.

### Limites

Aucun rendu interactif de fenêtre Windows, smoke du nouveau ZIP, parcours de touche/focus, ni intégration installée n’a été validé. La revue statique confirme les libellés et actions du code; elle ne prouve pas leur rendu, navigation clavier ou ergonomie. La matrice de parité reste à compléter.
