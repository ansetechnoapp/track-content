# Repli du bandeau dans `/tools` Desktop

## Contexte

Le 4 octobre 2026, l’utilisateur demande de pouvoir masquer le bandeau natif au-dessus de `/tools` pour agrandir la zone de travail, avec un bouton accessible dans le coin supérieur et un bandeau ouvert par défaut.

## Symptôme observé

La référence montre les commandes `/tools`, l’avis de statut et « Détails de session et de fichiers ». Ce bloc consommait une hauteur fixe au-dessus de la WebView intégrée.

## Cause confirmée

`Workspace::ui` dessinait le bandeau et ses détails avant d’attribuer le rectangle restant à la WebView. La WebView2 est une fenêtre enfant native; un bouton egui flottant sur son contenu risquerait d’être recouvert. Le bouton doit rester dans la barre native extérieure.

## Résolution

- Ajouter `header_visible`, initialisé à `true` à chaque lancement Desktop.
- Placer l’action de bascule tout à droite de la barre supérieure native, visible uniquement sur `/tools`.
- Quand le bandeau est masqué, omettre les commandes, l’avis, la progression, le journal et les détails; le rectangle restant est alors donné à la WebView.
- Mettre en pause le rafraîchissement périodique du journal pendant que le bandeau est caché. Le rouvrir actualise de nouveau son contenu.
- Si le bandeau masqué contient un avertissement ou une erreur, colorer l’icône persistante et montrer le message dans son infobulle.

## Prévention

Garder le contrôle de réouverture hors de la région masquée et au-dessus de la WebView2. Ne pas placer une fenêtre ou une zone flottante egui sur le contenu WebView enfant. Conserver un indicateur discret pour les erreurs/avertissements masqués.

## Validation

- `rustfmt --edition 2024 --check --config skip_children=true` sur `tools_web_workspace.rs` et `app.rs` : réussi.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` sous scheduler partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`) : réussi.
- Aucun test automatisé n’a été lancé.

## Limites / risques

La fenêtre Desktop et la WebView2 réelle n’ont pas été inspectées visuellement; le placement exact du bouton, le focus et les bornes après repli restent à qualifier en fenêtre. Le bandeau revient ouvert au prochain lancement, conformément au défaut demandé.
