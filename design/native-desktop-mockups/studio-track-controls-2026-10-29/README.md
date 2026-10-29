# Audit et correction des commandes de piste — 29 octobre 2026

La [fiche fonctionnelle](implementation-spec.md) distingue le rôle de chaque icône et les résultats des vérifications. La [proposition visuelle](proposal-track-controls.png) montre les états et le menu prévus; la capture post-build de l’implémentation est disponible ci-dessous.

L’audit a trouvé que le cadenas, l’œil, le haut-parleur et l’ellipse étaient seulement dessinés. Le marqueur à trois traits est bien un repère décoratif, pas un bouton. Les quatre commandes actionnables ont maintenant des cibles de clic séparées, des infobulles et un état relié à la composition, à l’aperçu et à l’export.

La [capture native diagnostique](post-build/audit-2026-10-29-01/editing-studio-timeline.png) montre les commandes dans l’en-tête d’une piste sur une fixture synthétique. Elle a été inspectée après build. Des événements pointeur egui confirment les bascules indépendantes du verrou, de la visibilité et de la sourdine, ainsi que l’ouverture du menu. Ses opérations utilisent les éditions annulables de la composition. Aucun clic ou test clavier en fenêtre de production n’a été effectué.

**Résultats :** 606 tests Rust réussis, 3 ignorés; 27 tests JavaScript réussis. La capture et son binaire de diagnostic sont décrits dans [le manifeste](post-build/audit-2026-10-29-01/snapshots.json). Le détail des corrections, des tests et des limites figure dans [la spécification et l’audit](implementation-spec.md).
