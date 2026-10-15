# Lisibilité du bouton « Choisir un projet » — 15 octobre 2026

La flèche de la capture utilisateur désigne le bouton de sélection du projet dans le bandeau Flow. Son fond clair et son texte presque blanc se confondent. La maquette conserve sa place et son action, avec un fond lin, un libellé aubergine et un contour visible.

![Comparaison avant/après du bouton dans le bandeau Flow](comparaison-bouton-projet.png)

La [spécification](implementation-spec.md) décrit l’état observé et la proposition. `baseline-user-annotated.png` conserve la capture reçue avec sa flèche; l’image de comparaison cadre la zone avant/après sans l’annotation.

## Revue du binaire compilé

La capture egui [post-build à 1280 × 820](postbuild-egui-project-picker-1280x820.png) a été prise sur `Screen::Browser` dans un profil temporaire isolé. Le bouton a le fond lin et le libellé aubergine dans le bandeau Flow; le rendu egui ne contient pas les pixels CEF. Le binaire diagnostic porte le SHA-256 `e8d13888820e6192d672479900a41ebb2d842dd5b2fc0b8e841126ff0497fac6`; la capture porte le SHA-256 `457f05c5dda8b2cbfc6822763aa739afefd9691ad51f62e0aed1de859520ecea`.

Le build passe avec des avertissements `dead_code` déjà présents dans les modules natifs; `cargo fmt --all -- --check` et `git diff --check` passent. Aucun test automatisé n’a été lancé.
