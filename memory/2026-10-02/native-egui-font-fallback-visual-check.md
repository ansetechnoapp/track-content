# Rendu egui et glyphes de navigation Desktop

## Faits observés

Le 2 octobre 2026, le paquet r24 lancé dans un profil `LOCALAPPDATA` temporaire avait une fenêtre Windows responsive dont les captures GDI (`CopyFromScreen` et `PrintWindow`) montraient une surface cliente blanche. Une capture du framebuffer fournie par le mécanisme de diagnostic eframe a rendu l’accueil visible; le premier diagnostic de fenêtre blanche était donc faux et venait de la capture GDI de la surface OpenGL. La capture du build debug courant montrait toutefois des carrés de remplacement à la place des glyphes `→` et `←` dans des boutons.

## Cause confirmée

La police embarquée par eframe ne contient pas les flèches Unicode observées dans ces libellés. La capture framebuffer directe montre l’interface après rendu et distingue ce défaut typographique d’une surface réellement vide.

## Résolution appliquée

Les flèches Unicode ont été remplacées dans `app.rs` par des libellés ASCII (`>` / `->`) ou du texte explicite (« Retour », « vers »). Les libellés de comparaison, l’entrée de catalogue de templates Motion et le statut de l’Animation des captures ont également été corrigés. `rg` ne trouve plus ces glyphes dans `src/` ni `resources/`.

## Prévention à conserver

Pour inspecter le rendu OpenGL d’eframe, utiliser son mécanisme de capture framebuffer; une capture GDI blanche sur cette machine ne prouve pas que l’interface est vide. Contrôler visuellement les glyphes après export depuis le framebuffer.

## Validation

- `cargo build --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml --features eframe/__screenshot` : code 0; capture framebuffer du build debug courant inspectée, flèches remplacées correctement.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 115 réussis, 0 échec, 1 test D1 réel ignoré par défaut.
- `cargo fmt --check` reste en échec sur de nombreux fichiers déjà non conformes; aucune reformattage de masse n’a été appliqué. L’assemblage Release r25 des sources corrigées est en cours.

Le snapshot r25 a ensuite échoué au smoke réseau HyperFrames; la cause et sa résolution sont consignées dans [`native-hyperframes-offline-checks.md`](native-hyperframes-offline-checks.md). Le paquet r26 construit depuis ces sources est vérifié par 7-Zip et passe le smoke complet d’installation depuis le ZIP, y compris la garde `fetch` HyperFrames. Ces nouveaux tests n’installent pas le paquet dans le profil utilisateur.
