# Correction ciblée du titre d’accueil — 10 octobre 2026

[Proposition déterministe](header-proposal.png), créée avant le changement Rust. Le périmètre est uniquement le bloc titre, aide et bouton de l’accueil; aucune refonte des autres contrôles.

Baseline du build courant avant correction: [capture native du diagnostic](../../../work/right-panel-resize-2026-10-10/run-1791644279378/released.png). Fixture sans projet, bouton désactivé. La vidéo utilisateur affiche le même bloc avec projet et bouton actif. Correspondance avec `src/app/home_dashboard_ui.rs`: titre à 26, aide à 14, bouton de 196×42, navigation existante vers Production. La capture montre l’aide sous le bouton; les images vidéo montrent aussi le titre masqué en largeur étroite.

Spécification: réserver explicitement 196 points au bouton avant d’allouer la colonne de texte; ne jamais laisser les deux enfants se partager implicitement toute la largeur. Sous 900 points utiles, placer le bouton sous le texte dans une ligne séparée. Conserver les trois textes exacts, l’état actif/désactivé selon le projet et l’infobulle existante. Les labels de mesure dans la maquette sont des annotations, pas des contrôles à implémenter. La couleur du bouton dans la maquette illustre son état actif; le diagnostic sans projet doit le montrer désactivé.

Revue avant code: les trois textes et l’action correspondent au code et à la capture. Seule la disposition change; le bouton illustré actif est un état proposé déjà pris en charge par le code. Aucun compteur, projet ou contrôle ajouté. Validation du rendu natif après correction à consigner dans le compte rendu d’incident.
