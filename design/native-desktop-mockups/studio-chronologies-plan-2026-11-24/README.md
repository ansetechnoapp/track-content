# Audit de reprise du plan Chronologies — 25 novembre 2026

## Résultat de l’audit

Le travail précédent existait encore en partie : les opérations métier multi-chronologies, l’affectation automatique des clips, la suppression SQLite et les onglets étaient présents. L’audit a trouvé des écarts d’interface et de persistance : le `+` de la timeline ouvrait encore l’ancien menu, le lecteur ne suivait pas clairement le nom de la chronologie, les filtres et boutons `+` des médias n’étaient pas reliés, la tuile de texte avec dépôt manquait, les menus de pistes n’offraient pas insertion au-dessus/en dessous et l’ordre choisi comme principale n’était pas conservé après rechargement.

## Corrections réalisées

- Le `+` de la timeline crée directement une chronologie; l’ancien menu et le séquenceur mort ont été retirés de ce bouton. Les onglets affichent l’épinglage et les actions de chronologie, et défilent lorsque leur contenu dépasse la largeur.
- L’ordre initial suit la date de création. Le choix de la chronologie principale est enregistré par projet dans `app_settings`, survivant aux éditions, rechargements et suppressions. Les écritures restent asynchrones et une synchronisation périmée ne restaure pas un ancien ordre.
- Le lecteur affiche la chronologie active. Une timeline vide présente le cadre de dépôt demandé. Les filtres **Tous / Vidéo / Image fixe / Audio** et le bouton `+` des sources disponibles sont branchés sur l’insertion à la tête de lecture.
- Le panneau **Texte** comprend la tuile **Texte par défaut**, son bouton `+` et le glisser-déposer vers une piste existante ou nouvelle. Les contrôles d’en-tête et de clic droit permettent d’insérer une piste au-dessus ou en dessous; l’infobulle de piste reflète son rôle.
- Un consommateur de fixture `gui-diagnostics` prépare une capture reproductible avec douze chronologies, des médias synthétiques accessibles et une chronologie vide. Cette fixture n’est activée que par le harnais diagnostique et ne charge aucun projet utilisateur.

## Preuves visuelles post-build

Les deux captures proviennent du même exécutable `gui-diagnostics` (`46e2e4d1ef59985187e69852837df5e77768a162feaad2e84cd37ab5286a7233`), à 1280 × 820 points. Elles ont été inspectées visuellement après le build. Les manifestes indiquent `fixtureRevisionUnchanged: true`.

- [Montage avec chronologie vide, onglets, filtres et boutons `+`](./post-build-chronologies-1280x820-r3/editing-studio-montage-video.png) — SHA-256 `f5c49dca27d2f9d5480f24e7351c80a6ded3a5894643931290a17e5d97da5332`. Le rendu montre le nom de la chronologie active, les onglets, les trois filtres/types avec compteurs, les trois boutons d’insertion et l’invite de dépôt.
- [Panneau Texte avec la tuile « Texte par défaut »](./post-build-text-panel-1280x820-r3/editing-studio-montage-video.png) — SHA-256 `68221b65702bfce51483b2bf1ef1bdf1b4bf709c7a5373b617620a013b3adfe2`. La composition de cette fixture contient aussi un clip synthétique déjà sélectionné; cette capture prouve le rendu du panneau et de la tuile, pas un clic sur son `+`.

Les états de fixture, empreintes et limites machine sont consignés dans les [manifestes chronologies](./post-build-chronologies-1280x820-r3/snapshots.json) et [texte](./post-build-text-panel-1280x820-r3/snapshots.json). `releasePackageTested`, `humanApprovalTested` et `actionParityTested` restent `false` : ces captures ne sont ni une validation du paquet distribué ni une interaction avec la fenêtre Desktop de l’utilisateur.

## Vérifications

- **17 tests ciblés réussis, 0 échec** : clic egui sur le `+` (1), chronologies/affinité/dépôt texte (12), ordre SQLite (1), géométrie des onglets (1), espace récupéré par la timeline (1) et import disponible sur piste verrouillée (1).
- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` réussit.
- `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --tests` réussit, avec les sept avertissements préexistants ci-dessous.
- Le build `gui-diagnostics` et `node --check native/track-content-desktop/packaging/test-gui-snapshots.mjs` réussissent.
- `git diff --check` réussit. Git affiche uniquement des avis de conversion de fins de ligne LF vers CRLF sur plusieurs fichiers Rust.

Le binaire de tests émet encore **7 avertissements `dead_code`** sur des éléments préexistants dans `src/app.rs`, `src/media.rs` et `src/speech.rs`; aucun avertissement ne vise les nouveaux changements de chronologie. Le plan demandait une sortie sans avertissement : ce point reste explicitement non satisfait plutôt que de masquer des avertissements hors du périmètre.

Le filtre large `editing_studio`, exécuté en série, rapporte **832 réussis, 2 échecs, 1 ignoré** (549 tests filtrés hors de cette suite). Les deux échecs sont `local_media_must_remain_inside_the_media_hub_and_match_its_hash` et `transfer_all_dry_run_then_confirm_inserts_three_verified_images_at_requested_times` dans `agent_cli::editing_studio::script_visuals`; les deux rencontrent le refus « sous-processus demande plus de ressources que le budget hérité ». Le test de géométrie qui échouait dans la première tentative a été corrigé et repasse. Aucune des deux erreurs ne vient des changements de chronologie; la suite large n’est donc pas déclarée entièrement verte.

## Limites de validation

Les tests du modèle couvrent la création, l’ordre, les pistes dédiées sans chevauchement, le partage des sources, l’import sur piste verrouillée, l’insertion et le dépôt du texte. Le test egui clique réellement le bouton `+` de création de chronologie. Les clics sur le `+` des cartes média et de la tuile texte, ainsi que le glisser-déposer depuis la tuile dans une vraie fenêtre native, n’ont pas été rejoués. Le rendu `Préparation…` du lecteur de la capture Texte est diagnostique et ne valide pas le pipeline vidéo/audio.
