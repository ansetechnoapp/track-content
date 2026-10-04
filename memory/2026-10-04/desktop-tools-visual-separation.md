# Séparation visuelle Atelier natif / Outils web

Date : 4 octobre 2026.

## Faits observés

Les captures reçues montrent `/tools` au centre de la fenêtre, entouré de la barre d’onglets, du rail natif, des entrées « Espace de travail » et du catalogue « Modules · /tools ». L’espace du navigateur était en attente et presque vide. Le bouton de mode changeait donc le contenu, sans marquer suffisamment la destination.

Dans `native/track-content-desktop/src/app.rs`, `Screen::Tools` utilisait le même menu, les mêmes onglets et les mêmes panneaux latéraux que les écrans natifs. La WebView occupait seulement le `CentralPanel` restant.

## Cause confirmée

La bascule changeait l’écran actif, mais le shell natif n’était pas conditionné par le mode. Ce choix de composition laissait visibles des contrôles qui appartiennent à l’atelier natif et réduisait la largeur disponible pour `/tools`.

## Résolution appliquée

- Le mode Outils web a une barre dédiée et contrastée, avec la marque Track Content, le mode actif et une action claire de retour à l’atelier natif.
- Les menus natifs, onglets, rail et navigation latérale sont masqués pendant que `Screen::Tools` est actif.
- La WebView utilise la largeur de travail libérée.
- L’attente avant ouverture est présentée comme un espace de production web, avec une consigne qui dépend de l’état de la session.
- Les détails de profil/session sont repliés pour ne pas encombrer l’espace courant. Les actions de session, de navigation, de récupération et de téléchargement restent présentes.
- Chaque message d’état Tools reçoit une sévérité explicite (information, succès, avertissement ou erreur) selon le résultat; la couleur est choisie d’après cette valeur, sans classifier le texte.
- Le passage vers l’atelier garde le protocole existant d’accusé de sauvegarde.

## Prévention à conserver

Un changement de mode principal doit rendre la destination immédiatement reconnaissable et retirer de l’écran les outils de navigation appartenant au mode précédent. La continuité fonctionnelle seule ne suffit pas à établir cette distinction.

## Validation et limites

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe sous le scheduler partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`).
- `cargo build --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe sous le même bail après avoir confirmé qu’aucun processus Desktop ne tenait l’exécutable.
- Après l’ajout de la sévérité typée, `cargo check` et `cargo build` passent de nouveau sous le scheduler partagé (4 096 Mio, 2 threads, même verrou).
- `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` passe après correction des retours à la ligne signalés lors du premier contrôle.
- `git diff --check` passe pour les fichiers source et documentation concernés.
- Ces compilations signalent quatre avertissements `dead_code` dans `app.rs`, `dossiers.rs`, `motion.rs` et `storage.rs`; aucun ne cible les changements visuels.
- Aucun test n’a été relancé et le binaire n’a pas été ouvert en fenêtre. Le rendu, les couleurs de statut, le focus, le DPI et la taille réelle de WebView2 ne sont donc pas validés visuellement.
