# Contrôles de contexte dans Outils web — 21 octobre 2026

## Portée et état

Changement ciblé du shell natif `Screen::Tools`, à 1 920 × 1 028, sur Windows. Le contenu de la WebView `/tools` reste séparé et n’est pas modifié.

La proposition place **Espace**, le projet actif et **+** au début de la rangée des onglets, dans cet ordre et aux positions montrées par la capture source. Le sélecteur **Espace** déjà visible dans le bandeau sombre est déplacé vers cette rangée; il n’est affiché qu’une fois. Les onglets gardent leur ordre, leurs libellés, leurs icônes et leur état sélectionné.

## Sources et limites

- [Capture cible fournie par l’utilisateur](baseline-tools-user-capture.png) : `Outils web` actif, état vide indiquant que le service local doit être vérifié, bandeau sombre et rangée d’onglets. Résolution 1 920 × 1 028. L’identité du build n’est pas visible.
- [Capture source des contrôles fournie par l’utilisateur](source-controls-user-capture.png) : position de **Espace**, du projet **Une minute pour commencer** et de **+** avant les onglets. Résolution 1 920 × 1 024. L’identité du build n’est pas visible.
- `agent-control.mjs status` a répondu `running:false`; `snapshot` a indiqué qu’aucune fenêtre Desktop n’était accessible. Le build des captures n’a donc pas pu être confirmé contre une fenêtre active.
- Les deux images sont des captures utilisateur, pas des fixtures synthétiques. La capture cible est comparée au code source actuel pour les contrôles et libellés visibles; le numéro ou l’empreinte du build reste à confirmer.

## Correspondance code–capture

Le code courant correspond aux contrôles pertinents visibles dans la capture cible : `top_toolbar` route `Screen::Tools` vers `tools_mode_bar`; ce bandeau contient le sélecteur de section, les commandes /tools et le menu **Espace**. `tab_bar` appelle seulement `workspace_tab_strip`, qui affiche les onglets **Studio de montage**, **Accueil agents**, **Navigateur**, **Nettoyage voix off**, **Outils web** et **HyperFrames Studio**. Le sélecteur de projet et **+** sont absents de cette rangée.

Dans le parcours natif courant, `top_toolbar` rend déjà le sélecteur de section, `active_project_selector` et le menu **+** avant `workspace_tab_strip`. `project_selector_ui.rs` résout le projet dans le registre; `try_activate_project_identity` applique la même sélection. La proposition réutilise ces propriétaires et actions sur `Screen::Tools`.

## Spécification d’implémentation

| Contrôle | Texte et position | Action à conserver |
|---|---|---|
| Section | **Espace**, premier à gauche avant les autres contrôles | Ouvre les choix existants **Atelier natif**, **Outils web**, **Studio de montage**, **HyperFrames Studio** et **Navigateur**. Depuis Outils web, la navigation conserve le parcours de sauvegarde de la WebView. |
| Projet | Titre du projet actif, largeur et style identiques au sélecteur natif courant | Liste les projets non archivés du registre; une sélection passe par `try_activate_project_identity`, avec le `projectId`, le titre et le `draftId` vérifiés. |
| Outils locaux | **+**, à droite du projet | Ouvre le menu existant **OUTILS LOCAUX**, ses vues disponibles, **Nouveau terminal** et **Ouvrir une image ou une vidéo…**. Les actions continuent d’utiliser les méthodes du panneau partagé. |
| Onglets | Après **+**, dans l’ordre visible de la capture cible | Garde l’activation, la fermeture, le défilement et l’état actif existants. |

État représenté : menus fermés, **Outils web** actif, état vide de la WebView conservé. Aucun changement des messages, commandes, sessions ou téléchargements du bandeau sombre; le sélecteur **Espace** est son seul contrôle déplacé.

## Revue de la proposition

[Maquette composite](tools-tab-context-controls-proposal.png) superposée à la capture cible. La rangée des contrôles suit les coordonnées approximatives de la capture source (Espace x=14, projet x=196, **+** x=479); les onglets originaux sont translatés pour préserver leur état et leur ordre. Le bandeau sombre redistribue les commandes restantes après le déplacement du sélecteur. Le texte **Une minute pour commencer** vient de la capture source, tandis que le reste de l’écran vient de la capture cible.

La maquette a été comparée aux deux captures et au code avant l’implémentation. C’est une proposition déterministe, pas une capture post-build. La vérification du build correspondant et de la fenêtre après compilation reste nécessaire pour confirmer la fidélité visuelle finale.

## Implémentation et validation

Les contrôles sont intégrés à `native/track-content-desktop/src/app/shell_ui.rs` et réutilisent les sélecteurs, le registre et le menu local existants. `rustfmt --edition 2024 --config skip_children=true --check` et `git diff --check` passent sur les fichiers concernés; aucun test n’a été lancé. La compilation native attend la fin du build CEF déjà actif : le scheduler rapporte une réservation de 8 threads alors que le plafond local est de 4. La fenêtre Desktop est fermée, donc aucune capture post-build n’est disponible à ce stade.
