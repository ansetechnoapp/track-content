# Spécification — en-tête compact du Studio de montage

## Écran, état et sources

- Écran natif : `Screen::EditingStudio`.
- État de la maquette : vue **Montage vidéo**, projet actif **Expérience avec une bouteille Mirinda**, clips visibles dans le snapshot c833. Cette image reste un contexte de conception; la source a changé depuis ce build.
- Baseline exacte avant implémentation : `baseline/current-source-montage-video-1493x832.png`, surface `editing-studio-text-audio`, viewport 1493 × 832 points/pixels. Elle conserve l’en-tête courant, mais le projet de diagnostic est vide et un avertissement de registre s’affiche.
- Source propriétaire : `native/track-content-desktop/src/app/editing_studio_ui.rs::TrackContentApp::editing_studio_screen`, avec les actions dans `studio_action_bar`, `composition_import_menu`, `toggle_studio_library` et `composition_export_button`.
- L’exécutable de la baseline exacte a le SHA-256 `C111DB00AA1F418B384C90A7148E6D10BF3DAE962C3EC2402D57E3320514D6A9`. Le PNG natif a été écrit et inspecté; le garde-délai de la surface diagnostique a ensuite terminé le processus avec le code 2. La capture du contenu du Studio n’est pas utilisée comme preuve de reflow.

## Layout implémenté

- À partir de 1400 points de largeur disponible dans le Studio, allouer une rangée de 30 points, à la hauteur des commandes : `Studio de montage` à gauche, suivi du sous-titre contextuel en style secondaire plus petit. Réduire l’espacement vertical autour du séparateur à cet endroit seulement; le bandeau complet mesure environ 42 points dans la capture.
- Les contrôles actuels restent visibles et à droite : l’icône de visibilité des vues (nom accessible **Afficher ou masquer les vues du Studio**), **Importer des médias**, **Bibliothèque**, **Exporter la timeline**. Leur comportement, leur taille et leur ordre de rendu sont conservés.
- Sous 1400 points, conserver les compositions responsive actuelles. Le breakpoint existant de 1000 points et les branches compactes ne changent pas.
- La baseline mesurée dans la capture fait 72 points.
- Reprendre les couleurs du thème existant (`STUDIO_CANVAS`, texte de l’en-tête et couleur secondaire actuels). Ne pas ajouter de fond, carte ou accent distinct.
- Pas d’animation; la géométrie est fixe au repos.
- Sous 1400 points, conserver les compositions responsive existantes; aucune action n’est retirée ni cachée par cette modification.

## Correspondance des contrôles et comportements

| Élément | Contrat actuel à préserver |
|---|---|
| Studio de montage | Titre de `Screen::EditingStudio` |
| Sous-titre | Dépend de `EditingStudioView` et de la présence d’une version de rendu |
| Icône de visibilité des vues | Contrôle checklist de `studio_view_visibility_control`, nom accessible **Afficher ou masquer les vues du Studio**; conserve ses quatre vues, les choix projet-scoped et son menu existant |
| Importer des médias | Menu vidéo, voix off, musique et effet sonore; désactivé sans projet |
| Bibliothèque | Ouvre/ferme le tiroir existant; non affiché sans projet |
| Exporter la timeline / Annuler le rendu | Garde conditions, libellé en cours et gestionnaire d’annulation actuels |

Le statut d’actualisation, les onglets de vue, le titre d’éditeur, l’aperçu, l’inspecteur et la timeline gardent leurs propriétaires et états. Ils se repositionnent sous l’en-tête plus court; aucune mutation de Composition n’est introduite.

## Résultat et limites de preuve

1. À 1400 points de contenu et plus, une seule ligne contient le titre, le contexte et les quatre contrôles.
2. La capture post-build à 1493 × 832 montre le bandeau réduit d’environ 72 à 42 points, avec le haut de la vue remonté. Les libellés des actions ne sont pas abrégés.
3. Le seuil de 1400 points est codé explicitement; seules les largeurs 1493 points ont une capture visuelle. Les branches sous le seuil ne sont pas modifiées, mais les frontières 1399/1400/1401 et la vue 980 ne sont pas capturées.
4. Le build final Debug `gui-diagnostics` passe avec 49 avertissements Rust. SHA-256 : `207D860166BF482072503B8449CDE5FA228D5B984274E6D4C01135959E10A37F`. La capture native est [`post-build/final-montage-video-1493x832.png`](post-build/final-montage-video-1493x832.png); elle utilise une fixture temporaire vide et prouve le rendu du bandeau, pas le reflow d’une timeline remplie, la lecture vidéo ou un HWND WebView2.
5. `rustfmt --edition 2024 --check` et `git diff --check` ciblés passent. Aucun test automatisé n’a été lancé; le focus, l’ordre Tab, les infobulles interactives et le menu de visibilité n’ont pas été exercés.
