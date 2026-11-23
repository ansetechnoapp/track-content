# Synchronisation externe des compositions — 22 novembre 2026

## Constat

`CompositionEditorState::poll_external_compositions` recevait les compositions depuis un worker séparé. Un résultat `Err` et la déconnexion du worker étaient consommés sans retour fiable; un échec pouvait rester affiché après une récupération; une composition active supprimée à distance restait sélectionnable. Le rafraîchissement réinitialisait aussi la piste sélectionnée et la zone de travail lors d’une nouvelle révision.

La revue indépendante a confirmé ces risques et signalé les réponses périmées à ignorer. Les changements étaient localisés dans un fichier Rust déjà modifié; ils ont été intégrés sans reformater les autres zones locales.

## Décisions et correction

- Le worker transporte l’identifiant du projet et la révision capturée. Les réponses et déconnexions ne produisent d’effet que si projet, révision et état d’édition correspondent encore; `dirty`, chargement/enregistrement, import média, aperçu en lecture seule et drag suspendent le commit.
- Les échecs de lecture, de lancement ou d’exécution du worker sont présentés avec contexte. Une erreur préexistante n’est pas écrasée; le prochain rafraîchissement reste possible après le délai de deux secondes déjà en place. Une réussite efface seulement le message propre à cette synchronisation.
- Une composition active absente du résultat est désélectionnée. Quand le même montage survit à une révision, la tête de lecture, le clip, la piste encore présente et la zone de travail valide sont conservés.
- Une revue du build courant a aussi trouvé des défauts de compilation dans les modifications locales proches : un `String` utilisé sans emprunt, un identifiant consommé puis réutilisé, `Rect::shrink` appelé avec un `Vec2`, un chemin de module de test incorrect et un argument `Response` manquant. Les corrections ont rétabli la compilation du binaire de test.

## Validation

- `cargo test --locked --offline --jobs 2 --bin track-content-desktop timeline_external_refresh -- --test-threads=1` : **8 réussis, 0 échec**, 1 355 tests filtrés.
- Le build de test a compilé l’état Rust concerné. Un contrôle `cargo check` séparé a également réussi avant les dernières extensions de garde; le build de test final confirme ensuite la compilation des gardes, de leur stockage de projet et des modules de test.
- `git diff --check` passe sur les fichiers de ce sous-lot. `rustfmt --check` ne passe pas sur `composition_editor.rs`, `chronology_tabs.rs` et `track_controls.rs` dans leur intégralité, car ces fichiers contiennent d’autres écarts de format préexistants dans le worktree. Les nouvelles lignes du correctif sont formatées; ces fichiers n’ont pas été réécrits globalement.
- Le dernier build de test signale encore trois avertissements : imports `EditingStudioView`/`RhythmToolChoice`, `chronology_tabs_bar` non appelé et méthode `add_track` non appelée. Ils restent des tâches de raccordement/nettoyage du lot UI et ne sont pas masqués par ce correctif.
- La compilation de `browser-runtime` n’est pas validée : `cef-dll-sys` ne peut pas lancer CMake, absent du PATH. Aucun smoke CEF en fenêtre n’a été exécuté.

## Suite du plan

Ce sous-lot ferme le défaut ciblé de rafraîchissement externe, pas l’audit C7 complet ni L15c. Continuer avec le tri des avertissements UI à partir des appelants réels, puis les tâches C7 restantes; conserver L15d avant l’audit FFI L16, conformément au plan qualité Rust.
