# Gestion des panneaux Desktop gauche, droite et bas

## Faits observés

- L’application Rust/eframe avait un volet de navigation gauche, un unique terminal dockable en bas ou à droite, et un panneau interne propre à Sites. Le terminal et les WebView occupaient directement des panneaux egui concurrents; sa bascule `toggle()` pouvait aussi lancer PowerShell.
- Le panneau droit ajouté est en lecture seule : écran courant, sélection de module quand elle existe, projet et état de liaison. Le rail gauche reste visible lorsque seule la navigation textuelle est repliée.
- egui conserve la taille d’un `SidePanel` par identifiant. Une seule largeur et un seul identifiant auraient mélangé la taille du contexte et celle du terminal après un changement de contenu.
- La préférence durable est un objet JSON versionné dans `app_settings`; la visibilité ne représente pas l’état du processus ConPTY.
- L’audit après implémentation a identifié trois défauts du calcul de largeur : largeur du contexte conservée après son repli, priorité implicite de la plus grande largeur quand le contexte et le terminal partageaient un hôte, et réservation du rail de 76 px sur `/tools` alors qu’il n’y est pas rendu.

## Cause confirmée

- `EffectiveLayout` contenait des champs entiers/enum et dérivait `Eq`. L’ajout de `right_panel_width: f32` rend cette dérivation invalide (`f32` n’implémente pas `Eq`).
- Le repli du contexte changeait le contenu réellement rendu sans recalculer la largeur droite; la navigation se repliait donc à tort dans le cas viewport 1000 px / rail 76 / navigation 270 / contexte 300.
- La fonction pure appliquait la constante du rail à chaque surface et combinait les préférences `context_width` et `terminal_right_width` par `max`, ce qui réduisait `/tools` de 76 px et empêchait le terminal à droite de suivre sa propre largeur.
- L’appel de vérification `node -e` depuis PowerShell a retiré les guillemets internes du JavaScript et Cargo n’a pas été lancé. Ce n’était pas un échec de compilation. L’appel via un runner `.mjs` temporaire a conservé les arguments.

## Résolution appliquée

- Ajouter `LayoutPreferences` et `EffectiveLayout`, avec bornes sur navigation, contexte, terminal droit et terminal bas; réduire temporairement les panneaux selon la largeur disponible sans modifier les préférences voulues.
- Recalculer la largeur de l’hôte après le repli contextuel; donner priorité à `terminal_right_width` quand le terminal est docké à droite; ne compter le rail que sur Atelier/Sites.
- Rendre l’unique terminal dans l’hôte bas ou droit partagé. Utiliser des IDs egui distincts pour contexte seul, terminal seul et onglets partagés afin de garder leurs largeurs séparées.
- Rendre les bascules de disposition, la barre Terminal et `Ctrl+J` neutres vis-à-vis du processus. Le bouton explicite **Démarrer** reste l’action de lancement; masquer ne tue pas le shell.
- Enregistrer les préférences après interaction, retenter une fois après deux secondes et afficher une action manuelle si l’écriture continue d’échouer.
- Corriger le dérivé de `EffectiveLayout` en supprimant `Eq`. Raccorder le bouton explicite à `open_and_start`, ce qui retire aussi l’avertissement de code inutilisé.
- Ajouter une annotation `&'static str` à la fermeture diagnostique déjà modifiée de `tools_web_workspace.rs` pour résoudre son inférence de type et permettre le contrôle Cargo; cette annotation ne change pas le comportement.

## Prévention

- Ne pas utiliser `Eq` sur une structure contenant `f32`; conserver `PartialEq` si l’égalité est utile.
- Ne pas coupler la visibilité d’un panneau à un effet de processus. Réserver le démarrage et l’arrêt aux actions explicitement nommées.
- Si des panneaux egui distincts ont des préférences de taille différentes, utiliser des IDs de persistance distincts ou synchroniser explicitement `PanelState`; `.default_width()` seul ne remplace pas un état egui déjà mémorisé.
- Pour un contrôle Cargo sous ordonnanceur depuis PowerShell, passer par un runner temporaire dans le dépôt courant appelant `runLocalCommand` et le verrou `cargo-target:native-track-content-desktop`; supprimer seulement ce runner après la commande.
- Dans les chemins de compactage responsive, recalculer la géométrie des panneaux réellement visibles avant de masquer une autre zone; ajouter un test par surface/configuration touchée.

## Validation

- `rustfmt --edition 2024 --check --config skip_children=true` sur `app.rs`, `layout.rs` et `terminal.rs` : réussi.
- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop layout::tests -- --test-threads=2` : 4 réussis, 0 échec; les cas couvrent le repli contextuel, la largeur du terminal partagé, `/tools` sans rail et la fenêtre minimale de 980 points.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` via `runLocalCommand`, bail 4 096 Mio / 2 threads et verrou Cargo : réussi sans avertissement après correction.
- Le premier runner de test a attendu que le scheduler dispose du budget mémoire (6 144 Mio en plus de la réserve de 8 192 Mio); son attente propre a été arrêtée sans toucher au `cargo run` déjà présent. Relance réussie après libération de budget; aucun processus étranger n’a été interrompu.
- La fenêtre Windows n’a pas été ouverte; dimensions, DPI, focus et bornes réelles de WebView2 restent à valider.

## Limites

La compilation et rustfmt ne valident pas l’ergonomie ni l’empilement de WebView2. Les captures egui synthétiques éventuelles ne remplacent pas une session Tools/Sites réellement intégrée. La compatibilité visuelle doit être vérifiée aux tailles minimales et usuelles avant de considérer la tranche acceptée.
