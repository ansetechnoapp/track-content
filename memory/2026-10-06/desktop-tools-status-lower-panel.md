# Déplacement du statut `/tools` dans le panneau inférieur

## Faits observés

Le 6 octobre 2026, la capture de Track Content Desktop encadrait le bandeau de statut `/tools` et le repli « Détails de session et de fichiers » au-dessus de la WebView. La flèche pointait vers la zone de panneau inférieur qui contient Terminal, Journal, Ports et Sortie.

## Cause de disposition confirmée

`tools_web_workspace::Workspace::ui` dessinait le statut et les détails avant de réserver à la WebView native le rectangle restant. Ce contenu réduisait l’espace de `/tools` alors que le panneau inférieur dispose d’une zone de diagnostic indépendante de la page.

L’audit de suivi a trouvé que le bouton de réaffichage ne faisait que basculer `header_visible`. Quand le panneau inférieur était fermé, le diagnostic redevenait autorisé mais restait invisible.

## Verrouillage initial du binaire et reprise

Lors du premier `cargo build`, le processus Desktop PID 12412 gardait le binaire de sortie ouvert; Windows a refusé de le remplacer. Son chemin a confirmé le verrou normal d’un exécutable utilisé, et aucune session n’a été interrompue. Lors de l’audit suivant, aucun processus Desktop de ce nom n’était actif; la reconstruction a alors réussi.

## Résolution appliquée

- Extraire le rendu du statut, du propriétaire D1 et du dernier téléchargement dans `show_panel_status_ui`.
- Appeler ce rendu dans le panneau inférieur après ses onglets et avant le contenu sélectionné, uniquement en mode `/tools`, de sorte que la zone reste disponible avec Terminal ou un autre onglet sans afficher un statut Tools périmé dans les autres écrans.
- Garder le bouton de repli de la barre supérieure comme contrôle d’affichage du bloc déplacé; lors du réaffichage, ouvrir aussi le panneau inférieur s’il était fermé. Cette visibilité ne démarre pas le terminal.
- Préciser dans les infobulles que le contenu se trouve dans le panneau inférieur.
- Documenter ce placement dans le plan de disposition natif.
- Ajouter un test de régression du cycle masquer/réafficher : le premier geste conserve le panneau fermé; le réaffichage l’ouvre; masquer ensuite le bloc ne referme pas le panneau.

Pendant l’audit, deux défauts de la suite préexistante ont aussi été corrigés : le test vocal vidait maintenant la liste des projets chargés avant d’ajouter son fixture, car son mutation par index supposait à tort que la liste démarrait vide; et le texte Dossiers précise maintenant explicitement que l’import métier D1 est une opération distincte, ce que son test de catalogue exigeait déjà.

## Prévention à conserver

Les diagnostics natifs de `/tools` doivent être affichés dans la coque Desktop hors du rectangle WebView2. Conserver le contrôle de visibilité en barre supérieure afin de pouvoir retrouver le bloc même quand son affichage est replié; quand la destination est masquée, son action de réaffichage doit aussi ouvrir l’hôte du contenu. Les avertissements/erreurs gardent leur icône de signalement.
Pour remplacer le binaire Desktop, attendre sa fermeture normale plutôt que de supprimer ou interrompre le processus qui le charge.

## Validation

- `rustfmt --edition 2024 --check --config skip_children=true` sur `tools_web_workspace.rs`, `bottom_panel.rs` et `tool_catalog.rs` : réussi.
- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` : 200 réussis, 0 échec, 1 ignoré. Les deux échecs initiaux ont été reproduits isolément, corrigés puis la suite complète a été relancée; le nouveau test de régression passe aussi.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` sous bail du scheduler (4 096 Mio, 2 fils CPU, verrou `cargo-target:native-track-content-desktop`) : réussi. Cinq avertissements `dead_code` subsistent dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`.
- `cargo build --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` sous bail du scheduler (4 096 Mio, 2 fils CPU, même verrou) : réussi après libération du binaire. Les cinq avertissements `dead_code` restent présents.
- `git diff --check` sur les fichiers touchés : réussi; Git signale seulement la conversion CRLF habituelle de fichiers suivis.
- Aucun affichage de la fenêtre Desktop/WebView2 n’a été effectué; le positionnement final en fenêtre réelle reste à observer.
