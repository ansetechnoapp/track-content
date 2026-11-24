# Thème global et Paramètres Desktop — 23 novembre 2026

## Constat

La préférence initiale du profil Desktop était **Automatique** et Windows était en thème clair. Dans `ui_theme::configure`, `ctx.all_styles_mut` recevait les visuels calculés depuis le seul thème actif; egui appliquait cette closure à ses styles clair et sombre. Au démarrage clair, cela remplaçait donc les visuels sombres mémorisés. La fiche **Projet actif** n’affichait que `projectId` et `draftId`, et l’état automatique était la seule ligne conditionnelle sous les boutons.

## Cause confirmée

egui 0.33.3 conserve deux styles et `all_styles_mut` les modifie tous les deux. Le correctif doit choisir une palette par `Theme` et réserver `all_styles_mut` aux dimensions partagées. Le plan fourni proposait un rollback `Appearance(previous)`, mais le variant existant contenait seulement la valeur demandée : ce binding aurait restauré la nouvelle préférence. L’action porte maintenant les valeurs `selected` et `previous`.

L’audit a aussi relevé qu’une mise à jour de l’état avant SQLite n’appelait pas elle-même le changement de thème egui ni `request_repaint`. Le thème pouvait donc attendre un autre cycle UI; le clic l’applique maintenant explicitement avant de lancer le worker.

## Résolution

- `ui_theme::configure` applique les visuels indépendamment via `style_mut_of(Theme::Dark, ...)` et `style_mut_of(Theme::Light, ...)`, puis règle l’état effectif depuis `ctx.theme()`; les espacements communs restent appliqués aux deux styles.
- Le clic apparence met `shell.ui_appearance` à jour, applique `Appearance::apply` et `ui_theme::configure`, puis demande un repaint avant le worker SQLite. Un échec d’écriture ou de création du worker rétablit la préférence précédente; le traitement demande aussi un repaint après la restauration.
- Une ligne petite, tronquée et de hauteur fixe affiche l’état Auto/Clair/Sombre sous les boutons.
- **Informations locales → Projet actif** montre aussi le titre éditorial lorsqu’il est disponible.
- Le test `theme_switching_preserves_dark_visuals` vérifie la séquence clair puis sombre.

## Validation

- Après le repaint explicite, `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_theme -- --test-threads=1` : **6 réussis, 0 échec**. `cargo run --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` reconstruit et ouvre la fenêtre native.
- Capture observée à 1280 × 820; clics post-build vérifiés Auto → Sombre → Clair → Auto. Les quatre états gardent la même hauteur de ligne et la fiche montre « Maison dans la forêt » avec ses identifiants. Le réglage final reste Auto, comme au démarrage.
- Captures egui du profil local `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\` : Auto initial `2129847e5a2a9a56187579c61f7704125943fed828c57fd877b499f2585bbd7d.png`; Sombre `390cae9246e4b59cdda231cd5cd0c3306016a9cc005b1434ab6843384cbeb48c.png`; Clair `b29817164245cda3ed96f3b7dae5c3ffa31313577ecb2e79dbb80cdae6634a7a.png`; Auto final `076ba6ec1645d65110c63845690cb2b0860e8932667acb6e9862ebe02bf5a625.png`.
- `git diff --check` et `rustfmt --edition 2024 --check` passent sur les deux fichiers Rust touchés.
- Le chemin de rollback SQLite n’a pas été provoqué artificiellement; son rétablissement est couvert par le flux de code, pas par un test d’échec dédié.
