# Contrat d’implémentation — Audio compact

## Portée

Corriger uniquement `native/track-content-desktop/src/app/editing_studio_audio_ui.rs::audio_workbench_compact`. Ne pas modifier la logique de `audio_timeline_panel`, le seuil de largeur, les contrôles de Mixage, les sources, les autres vues du Studio, ni les changements locaux préexistants dans ces fichiers.

## Composition cible

Viewport de référence : 1280 × 820 pixels capturés, facteur effectif observé de 1,0; le dock Navigateur réduit le Studio à environ 920 pixels utiles et déclenche `available_width < 1000.0`.

1. Garder les onglets compacts existants en haut : **Sources & Skills**, **Aperçu**, **Mixage**. Leur sélection continue de contrôler le panneau supérieur. Si aucun panneau compact n'a déjà été choisi, sélectionner **Aperçu** par défaut; préserver toute sélection explicite.
2. Allouer une zone supérieure bornée pour le panneau sélectionné, avec le minimum de corps déjà utilisé par le mode large (200 points). Conserver son contenu et ses comportements.
3. Sous cette zone, afficher le séparateur glissable vertical existant visuellement dans le mode large, avec son aide « Faire glisser pour redimensionner la timeline » et le curseur de redimensionnement vertical. Réutiliser l’état `text_audio_timeline_height`; minimum 180 points, hauteur par défaut 220 points et plafond compact limité par l’espace restant, avec plafond absolu de 520 points.
4. Appeler `audio_timeline_panel` sous le séparateur avec cette hauteur. Il conserve ses quatre rangées, ses contrôles et son scroll horizontal.
5. Quand **Aperçu** est sélectionné, borner le rectangle de preview à la zone supérieure et retourner ce rectangle à l’appelant comme aujourd’hui. Les overlays TTS/Skills restent bornés à `studio_bounds` et ne changent pas.

Le calcul vertical reprend le contrat du mode large : réserve de 16 points, `timeline_min_height = 180`, `body_min_height = 200`, hauteur de timeline mémorisée ou 220 par défaut. Si l’espace disponible ne permet pas les deux minimums, conserver le clamp existant et laisser le conteneur parent gérer le manque de hauteur; ne pas réduire la timeline à zéro.

## Acceptation

- À moins de 1000 points de largeur utile, la timeline Audio reste visible quel que soit le panneau compact sélectionné.
- Si l'utilisateur n'a pas encore choisi de panneau compact, **Aperçu** est sélectionné par défaut, comme dans la capture de référence **Montage vidéo**.
- Les quatre rangées **Passages (repère)**, **Voix**, **Musique** et **Effets sonores** sont rendues; les clips audio restent sélectionnables.
- Le panneau supérieur sélectionné conserve ses contrôles; la sélection **Aperçu** ne retourne jamais un rectangle qui déborde dans la timeline.
- Le séparateur redimensionne la timeline et persiste la hauteur dans le même état UI que le mode large.
- Au-dessus du seuil, la disposition large et les panneaux déjà espacés restent inchangés.

## Preuve et statut

La comparaison pré-code est consignée dans `README.md` et dans les images `mockup/audio-compact-timeline-proposal.png` et `mockup/audio-compact-preview-timeline-proposal.png`. La première correction (timeline persistante) a été compilée dans le bundle `e1b9e0c8affe52dfd761b99fbd18594407ea4bf4af924bc0ebe709eb5478b61e`. La mise à jour du 11 novembre ouvre **Aperçu** lorsqu’aucun panneau compact n’a été choisi; elle compile dans le bundle `1d61cbd7be704627db069904c811d3199cde7cb779c35ef6e5b7d0e56fdc1f26`. La capture synthétique 980 × 780 est conservée dans `post-build/editing-studio-audio-compact-preview.png` avec son manifeste `post-build/snapshots-preview.json`. Elle confirme **Aperçu** et les quatre rangées, mais pas les pixels WebView2/CEF, le dock navigateur réel, les gestes de sélection ou le redimensionnement interactif. Le bundle reste non activé; `agent-control status` ne détecte aucune session Desktop. Aucun test automatisé n’a été exécuté.
