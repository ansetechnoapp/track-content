# Accueil du panneau — proposition pré-code

> **Version antérieure.** Cette proposition décrivait un sélecteur à vue unique. Après la précision de l’utilisateur, elle est remplacée par l’[implémentation des onglets multiples](../work-panel-multi-tabs-2026-10-11/README.md) : Accueil seul au démarrage, Navigateur prioritaire mais fermé, et vues ouvertes explicitement dans la barre.

## État représenté

- Capture de référence utilisateur : `panel-launcher-baseline-user.png`, 1919 × 1025 px. Elle montre le panneau commun ancré à droite, le projet « La discipline bat la motivation », deux échecs HyperFrames et les compteurs visibles sur l’accueil.
- Proposition : `panel-launcher-home-proposal.png`, même fenêtre et même contexte. Les flèches d’annotation et le terminal courant ont été remplacés par la nouvelle vue d’accueil; les données affichées dans le résumé et l’activité viennent de la capture, sans ajout fictif.
- Le code courant confirme les libellés et actions décrits dans `src/app/work_panel_ui.rs`, `src/work_panel.rs`, `src/app/home_dashboard_ui.rs` et `src/app/run_state.rs`. La capture est une référence utilisateur; l’empreinte du build source n’est pas disponible.

## Hiérarchie et libellés

1. Barre du panneau : sélecteur « Accueil » immédiatement avant le bouton « + » conservé. Position, agrandissement et masquage restent accessibles à droite.
2. Titre « Votre espace de travail » et aide « Accédez aux vues utiles et reprenez l’activité importante. »
3. Quatre vues ouvrables en cartes compactes : **Journal** (« Suivre le journal de la tâche /tools »), **Sortie** (« Consulter les sorties d’une exécution »), **Ports** (« Repérer les ports locaux actifs ») et **Terminal** (« Accéder aux sessions PowerShell »). Le classement est dynamique selon les choix explicites; l’ordre de première ouverture et les égalités sont Journal, Sortie, Ports, Terminal.
4. Section **Activité récente** avec les entrées réelles disponibles et l’action **Tout voir** vers Opérations et résultats. Sans entrée, afficher un état vide clair et garder l’accès à l’historique.
5. Résumé **En bref** en bas : projet actif, nombre d’exécutions de scripts en cours et nombre d’éléments à reprendre. Les valeurs proviennent du snapshot existant; aucun projet ni compteur n’est simulé.

## Comportement

- **Accueil** est la vue interne initiale; le panneau reste masqué au démarrage si la préférence actuelle le demande. Le premier affichage du panneau montre Accueil, puis masquer/réafficher conserve la vue sélectionnée.
- Le sélecteur regroupe toutes les vues du panneau; Navigateur, Aperçu vidéo et Média n’y apparaissent que selon leurs gardes existantes. Leurs fermetures restent accessibles dans le menu.
- Le « + » conserve ses entrées actuelles : **Nouveau terminal**, **Navigateur intégré**, **Ouvrir une image ou une vidéo…**.
- Les compteurs locaux n’augmentent que lors d’un choix explicite. Ils sont sauvegardés dans les préférences existantes et ne démarrent ni PowerShell ni `/tools`.
- Dans un panneau étroit ou bas, le sélecteur utilise un libellé compact, le `+` reste accessible et le contenu défile.

## Vérification pré-code

La proposition conserve le shell, les couleurs sombres, le projet et les états d’activité réels visibles dans la capture. Le bouton « + » demeure distinct du sélecteur. Les vues conditionnelles sont regroupées pour que le sélecteur puisse toujours refléter la vue active. Cette image est une proposition de disposition, pas une capture de comportement du build.

## Implémentation et revue finale

- **Accueil** est la vue initiale; la barre affiche la vue active juste avant le `+`. Le menu `+` conserve ses trois actions. Les sélections explicites classent les cartes et les vues selon des compteurs persistés dans `desktop_layout_v1`; les préférences précédentes et le schéma restent compatibles.
- L’activité et les résumés réutilisent les états du tableau de bord. Le profil de capture n’a aucun projet ni aucune activité : les états vides sont donc visibles, sans données de démonstration. L’aperçu vidéo rejoint les commandes `×` des vues conditionnelles et son chargement est annulé à la fermeture.
- La suite native `gui-diagnostics` passe (**306 réussis, 0 échec, 1 ignoré**). `rustfmt --check` et `git diff --check` passent.
- Les [captures finales](README.md) montrent l’atelier natif en thème sombre, à droite et en bas, en 1600 × 1000 puis 980 × 680. Elles valident les pixels du panneau et les états vides; le harnais neutralise les clics, donc l’ouverture des menus et les actions de sélection ne sont pas présentées comme une interaction testée par capture.

### Audit de régression post-implémentation

- L’audit a repéré une course possible lors de la fermeture de Navigateur pendant la transition depuis Outils web : la sélection en attente pouvait le réactiver. La fermeture efface maintenant cette activation en attente; un test couvre le cas.
- Les identifiants interactifs des cartes sont liés à la vue, pas à sa position dans le classement, pour éviter de transférer l’état d’interaction quand l’ordre change.
- La suite native complète après ces corrections passe (**306 réussis, 0 échec, 1 ignoré**). Les captures corrigées et le défaut de liste blanche du harnais sont documentés dans le [dossier de référence](README.md); la fermeture pendant transition reste couverte par le test d’état, sans simulation d’un clic natif sur la fenêtre.
