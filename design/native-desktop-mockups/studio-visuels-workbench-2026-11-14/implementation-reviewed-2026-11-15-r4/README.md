# Revue diagnostique — Visuels du script

Captures prises le 15 novembre 2026 depuis `target/debug/track-content-desktop.exe`, recompilé avec la feature `gui-diagnostics`. Les trois manifestes utilisent le même binaire (`d979da4d966f3e2e90547846b730ec44e1168430a8e927c16954ff6e0286b418`). Chaque profil temporaire contient un script, une composition et une illustration PNG 16:9 générée par la fixture; aucun média ni projet utilisateur n’est lu ou modifié.

## Résultat visuel

- La timeline affiche deux rubans séparés : Script / Voix et Visuels.
- La vignette générée est chargée en arrière-plan dans la galerie et le ruban Visuels.
- Le grand aperçu photo apparaît dans l’inspecteur à 1920 × 1080; à 1280 × 820 il commence dans la zone visible, et à 980 × 780 il est accessible en faisant défiler la colonne inspecteur.
- Les cartes préservent le ratio 16:9 de la composition et l’image n’est pas déformée.
- À 980 × 780, les filtres passent sur une seconde ligne et les panneaux ne se chevauchent pas.

## Limites de validation

Ces captures valident le framebuffer natif avec des données synthétiques. Les manifestes indiquent `visualInspectionComplete: true`; `actionParityTested`, `humanApprovalTested` et `releasePackageTested` restent `false`. Elles ne démontrent donc pas les gestes, l’approbation, le remplacement en situation réelle ni le paquet de diffusion.

La compilation diagnostique a réussi avec 24 avertissements `dead_code`, principalement dans des helpers de vues historiques non utilisés. Le parcours final sur un projet réel réservé aux essais reste à exécuter après désignation de ce projet.
