# Nouvelle production v5.21 — parcours de plan agent

## Périmètre

Cette tranche redessine l’écran natif Rust de Nouvelle production. La page métier React `/tools` est exclue à la demande de l’utilisateur; la coque native Outils web, sa WebView2 et ses docks restent dans le programme de refonte.

## Direction de conception

Le profil n’est plus un grand formulaire linéaire. L’interface suit le travail dans son ordre réel : choisir une recette, qualifier le brief et la source, lire le graphe de dépendances, puis traiter la revue humaine. Le catalogue donne une fiche complète à la recette sélectionnée. Le projet actif reste visible et les étapes qui exigent un contexte restent bloquées sans celui-ci.

- [Catalogue des profils](native/production-profile-catalog.png)
- [Brief actif avec champs manquants](native/production-brief-active-blocked.png)
- [Plan illustratif et dépendances](native/production-plan-dependency-map-synthetic.png)
- [Revue humaine illustrative](native/production-human-review-synthetic.png)
- [Garde projectless](native/production-projectless-guard.png)
- [Planche contact](native/production-v521-contact-sheet.png)
- [Notes code–capture–maquette](implementation-notes.md)
- [Baseline du build avant implémentation](../observations/build-current/production-current-v521-manifest.json)

## État avant implémentation — baseline du 8 octobre

Avant cette tranche, `production_ui.rs::production_screen` présentait neuf profils dans une liste déroulante au-dessus d’un formulaire linéaire. La création passait par `run_state.rs::create_plan` puis `planner.rs::build_plan`. Les gardes métier exigeaient un projet actif et son `projectId`, le titre exact du projet, un brief non vide et les sources requises existantes. Le bouton restait activable et le refus arrivait après le clic. La baseline et les propositions restent archivées pour comparer l’ancien parcours à la nouvelle composition.

La recette « Explication de données » v3 construit quatre tâches : inspection locale en lecture seule, classification, préparation des graphiques, puis revue humaine avant les opérations de montage CapCut. Dans le nouveau parcours, les tâches et la revue n’apparaissent qu’à partir d’un plan réel; les schémas fournis avec la proposition restent explicitement illustratifs.

## Implémentation native — 9 octobre 2026

`production_screen` présente maintenant quatre étapes : **Profil**, **Brief et sources**, **Plan**, **Revue humaine**. Le catalogue affiche les neuf recettes en cartes avec une fiche de détails; le brief sépare le contexte exact du projet, le résultat attendu et les ressources requises. Le plan utilise des cartes de tâches et leurs dépendances. La revue est une étape séparée et ne devient disponible que pour une vraie tâche `awaiting_review` après ses dépendances.

L’affordance suit les gardes réelles : les étapes Plan et Revue sont indisponibles sans plan; la préparation du brief demande le projet actif, un titre identique, le résultat attendu et les champs requis non vides. Le chemin de source est revérifié par `build_plan` au moment de la création; l’interface ne touche pas au disque à chaque rafraîchissement. Le constructeur reste l’autorité finale. Sélectionner une autre recette efface les entrées et l’état périmé du plan.

La mise en page garde les quatre étapes sur une ligne. Le catalogue passe de trois colonnes et une fiche à droite, à une liste avec fiche, puis à des cartes empilées selon la largeur. Le brief passe de deux colonnes à une seule. À 980 × 680, seule la partie haute de la bibliothèque ou du formulaire tient dans la capture; la suite reste dans la zone défilante.

Captures du binaire `gui-diagnostics` après compilation :

- [Catalogue avec projet de fixture](../observations/build-current/production-current-v521-active-final.png)
- [Catalogue sans projet actif](../observations/build-current/production-current-v521-projectless-final.png)
- [Brief avec projet de fixture](../observations/build-current/production-current-v521-brief-active-final.png)
- [Brief sans projet actif](../observations/build-current/production-current-v521-brief-projectless-final.png)
- [Catalogue à 980 × 680](../observations/build-current/production-current-v521-active-narrow-final.png)
- [Brief à 980 × 680](../observations/build-current/production-current-v521-brief-active-narrow-final.png)
- [Manifeste avec empreintes et états vérifiés](../observations/build-current/production-current-v521-implementation-manifest.json)

`cargo check --features gui-diagnostics` et la compilation du binaire de diagnostic ont réussi. Les captures sont en lecture seule dans une fixture temporaire synthétique; aucun plan, run, tâche ou décision humaine n’a été créé. Les vues d’un plan enregistré et d’une tâche en revue n’ont donc pas été capturées; la parité des actions, les états d’erreur/reprise et le paquet de publication restent à valider séparément. Aucun test n’a été lancé.
