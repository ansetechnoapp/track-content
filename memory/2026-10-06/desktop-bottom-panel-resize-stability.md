# Redimensionnement stable du panneau inférieur

## Faits observés

Le panneau utilitaire inférieur de Desktop était créé avec `TopBottomPanel::resizable(true)` et une hauteur initiale de 228 points. Le callback du panneau affichait les onglets et leur contenu, mais ne réservait pas explicitement tout l’espace intérieur redimensionné. Cette hauteur n’était pas enregistrée dans `LayoutPreferences`.

## Cause confirmée

La documentation locale d’egui 0.33.3 précise qu’un `TopBottomPanel` redimensionnable doit contenir une UI qui prend l’espace disponible. Sans cela, la taille mesurée à partir du contenu peut reprendre le dessus sur la taille manipulée. Le panneau utilitaire ne satisfaisait pas explicitement ce contrat. La hauteur fixe de 228 points n’était pas la seule cause du retour pendant le glisser, mais elle était aussi la seule hauteur initiale utilisée après la perte de l’état temporaire egui ou au redémarrage; à la différence du terminal transversal quand il est docké en bas, elle n’était pas persistée par Desktop.

## Résolution appliquée

Le callback appelle maintenant `Ui::take_available_space()` avant de dessiner le contenu. La préférence globale `utility_panel_height` mémorise ensuite la hauteur rendue pendant le glisser; les valeurs valides sont bornées à 135–380 points et réutilisées comme hauteur initiale. Le champ est ajouté sans changer la version du schéma, car `LayoutPreferences` fournit déjà des valeurs par défaut aux champs absents : les profils existants restent compatibles.

## Prévention à conserver

Lorsqu’un panneau egui est marqué redimensionnable, faire remplir l’espace disponible par son UI interne (`take_available_space()` ou un widget qui s’étend réellement) et persister la dimension dans les préférences de layout si elle doit survivre à la recréation ou au redémarrage.

## Validation et audit correctif réalisés

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` et `cargo build` avec les mêmes options : réussis sous le scheduler partagé, 4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`; cinq avertissements `dead_code` préexistants.
- Le premier build des tests ajoutés a échoué parce que le test importait `egui` comme crate directe, alors que le manifeste n’expose que `eframe`; l’API est donc importée via `eframe::egui`. C’était une erreur de harnais, pas du correctif applicatif.
- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop layout::tests -- --test-threads=1` passe sous un bail scheduler partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`) : **9 réussis, 0 échec**. Le test de glisser reproduit la mise à jour de la préférence pendant que le bouton reste enfoncé, puis recrée le contexte egui et vérifie la restauration des hauteurs agrandie et réduite. Les autres tests couvrent les bornes et la valeur par défaut des préférences historiques sans le nouveau champ.
- `rustfmt --edition 2024 --check native/track-content-desktop/src/layout.rs` et `git diff --check` passent. Le bloc modifié de `app.rs` ne figure pas dans le diff rustfmt ciblé; le fichier complet garde des écarts de formatage antérieurs ailleurs.
- L’inspection confirme que la valeur mesurée pendant le glisser est affectée aux préférences seulement quand le bouton principal est tenu, que le flush DB attend son relâchement, et que le chargement normalise la préférence sauvegardée. Aucune autre erreur n’a été trouvée dans ce chemin.
- Le test simule le panneau egui en contexte sans fenêtre. Le glisser, la restauration visuelle après fermeture/réouverture et le redémarrage n’ont pas été observés dans une fenêtre Desktop réelle; ces comportements restent à confirmer sur l’application lancée.
