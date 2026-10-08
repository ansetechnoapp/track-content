# v5.15 — Poste de travail Variations visuelles

La page native est recomposée en deux zones opératoires plutôt qu’en une longue succession de panneaux : à gauche, liaison et médias du draft, puis les quatre commandes d’inspection/préparation; à droite, état de la surveillance miroir et ses trois commandes. Le rail, les onglets, le dock `Infos projet`, le Terminal et les fonctions natives du shell restent accessibles.

![Projet lié, fixture synthétique sans média, rapport ou reçu watcher](native/visual-variation-active-linked-empty.png)

![Garde de liaison exacte sans projet](native/visual-variation-needs-exact-link.png)

La [comparaison code–capture–maquette](implementation-notes.md) consigne les commandes, la garde, les états absents et le mouvement proposé. Les captures fraîches et leurs empreintes sont dans le [manifeste v5.15](../observations/build-current/module-visual-variation-current-v515-manifest.json).

La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` et les deux titres identiques sont synthétiques. Aucun média, rapport, sélection, précontrôle, état watcher, plan, run ou résultat n’existe dans les profils capturés. Les exemples de panneaux vides restent des propositions de présentation. Aucune commande n’a été actionnée; `actionParityTested` est faux. Les pages métier React `/tools` sont exclues.
