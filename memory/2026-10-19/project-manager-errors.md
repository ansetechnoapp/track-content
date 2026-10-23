# Erreurs du registre projet et du gestionnaire — 19 octobre 2026

## Contexte

Les captures du logiciel montraient une erreur de relecture du registre dans le Studio de montage. Le dossier `project/00000011` existait avec le brief de l’utilisateur dans `users.md`, mais sans `Info.md` ni identité liée.

## Causes confirmées

- L’absence de `Info.md` faisait échouer la relecture de `00000011`.
- `project:dossiers preview` ne pouvait pas démarrer : `buildGenericPlan()` contenait des backticks non échappés autour de `users.md` dans un littéral de gabarit JavaScript.
- Le lecteur Desktop affichait le texte brut d’une erreur Windows en anglais lorsque le fichier était absent.

## Résolution

- Les backticks autour de `users.md` sont échappés; le gestionnaire peut analyser et prévisualiser le dossier.
- Le diagnostic Desktop indique maintenant en français que `Info.md` manque et que le dossier doit être initialisé par le gestionnaire canonique.
- Après autorisation de choisir le titre, le projet `00000011` a été initialisé avec le titre **« Une minute pour prendre soin de soi »**, dérivé du brief. Le gestionnaire canonique a créé la liaison Studio/CapCut et les fiches du projet. `users.md` a été conservé inchangé.

## Validation

- `node --check tools/project-dossier-manager.mjs` réussit.
- Le gestionnaire canonique a terminé sans erreur : 11 projets locaux, 11 Studio, 29 entrées d’inventaire CapCut, aucune erreur; la synchronisation Desktop a rapporté 11 projets et `in_sync`.
- `pnpm run project:registry-audit` confirme 11 identités canoniques, 11 entrées d’index, 11 projets Desktop et 11 projets Studio/D1; état synchronisé.
- La commande native `projects list` confirme 11 projets et `synchronization.verified: true`, avec l’identité `00000011` et ses deux identifiants liés.
- `cargo check --locked --offline --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit. La reconstruction Debug du binaire a été effectuée après vérification qu’aucune fenêtre Desktop n’était ouverte.
- `git diff --check` ciblé réussit. Aucun test automatisé ni essai en fenêtre n’a été demandé ou exécuté.

## État restant

Le dossier et son brouillon CapCut vide sont initialisés; le contenu vidéo reste à produire. `users.md` est préservé. Le registre est synchronisé, mais l’affichage après rechargement de la fenêtre n’a pas été observé.
