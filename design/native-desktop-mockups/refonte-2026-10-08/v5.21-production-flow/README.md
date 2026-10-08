# Nouvelle production v5.21 — parcours de plan agent

## Périmètre

Cette tranche concerne l’écran natif Rust de Nouvelle production. L’interface métier React `/tools` est exclue à la demande de l’utilisateur; la coque native Outils web, sa WebView2 et ses docks restent dans le programme de refonte.

## Proposition

Le profil n’est plus présenté comme un grand formulaire linéaire. La composition suit le travail dans son ordre réel : choisir une recette, qualifier le brief et la source, vérifier le contexte projet, puis lire le graphe de dépendances et les étapes de revue humaine. La garde projectless dispose d’un état autonome. Les contrôles ne deviennent disponibles qu’à partir du contexte requis; ce verrou visuel est une proposition cohérente avec les validations du domaine.

- [Catalogue des profils](native/production-profile-catalog.png)
- [Brief actif avec champs manquants](native/production-brief-active-blocked.png)
- [Plan illustratif et dépendances](native/production-plan-dependency-map-synthetic.png)
- [Revue humaine illustrative](native/production-human-review-synthetic.png)
- [Garde projectless](native/production-projectless-guard.png)
- [Planche contact](native/production-v521-contact-sheet.png)
- [Notes code–capture–maquette](implementation-notes.md)
- [Captures du build actuel et empreintes](../observations/build-current/production-current-v521-manifest.json)

## Vérification du code actuel

`production_ui.rs::production_screen` expose neuf profils triés par titre et sélectionne par défaut « Explication de données » v3. La création passe par `run_state.rs::create_plan` puis `planner.rs::build_plan`. Les gardes métier exigent un projet actif réel, son `projectId`, le titre exact du projet, un brief non vide et un fichier source requis qui existe; les autres paramètres sont également validés. Le contrôle « Construire et enregistrer le plan » reste actuellement cliquable même lorsque ces exigences ne sont pas satisfaites; le refus est donné après activation. Les propositions le désactivent avant résolution. C’est une amélioration d’affordance proposée, pas une description du code actuel.

La recette « Explication de données » construit quatre tâches : inspection locale en lecture seule, classification de la demande, préparation des graphiques, puis revue humaine avant les opérations de montage CapCut. Le graphe de la maquette représente ces dépendances sans prétendre qu’un plan a été enregistré. Les vérifications locales sont séparées du lancement. Une décision humaine n’existe qu’à l’état `awaiting_review`, après les tâches dépendantes; l’approbation revalide le `projectId` exact, et un refus demande une note.

## Provenance et limites

Les deux images `production-current-*.png` sont des captures en lecture seule du build `gui-diagnostics`, avec un projet fictif ou sans projet. Le manifeste donne son empreinte et confirme que la révision de fixture n’a pas changé, qu’aucun plan, décision humaine, run, tâche ou opération n’a été créé et qu’aucune action n’a été lancée. Les étapes de plan et de revue dans les propositions sont explicitement illustratives. Aucun fichier média réel n’a été ouvert.

Les états après saisie valide, précontrôle, enregistrement réel, exécution des contrôles, `awaiting_review`, approbation/refus réel, erreur et reprise restent à capturer avant l’implémentation. Aucun code d’interface Rust ou React n’a été modifié et aucun test n’a été lancé.
