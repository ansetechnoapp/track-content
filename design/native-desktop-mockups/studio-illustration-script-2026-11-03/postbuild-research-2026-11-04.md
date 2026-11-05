# Recherche d’images et de vidéos — revue post-build du 4 novembre 2026

## Livraison

Build diagnostique `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` réussi. Bundle `d85c6b4898e76a61a0fd93e36c21eaf6e730a6af3e48b77fcd645838a744f126`; SHA-256 de l’exécutable `afddf2c46f8e655f3ffbb78bcc48a5d4f88f3c14f2a87d04f0af867934a2a6be`. Trois avertissements restent dans `composition_editor.rs` (`video_insert_start`), `sites/flow_browser/embed.rs` (`Component::start`) et `storage.rs` (deux méthodes mortes); aucun ne cite les modules modifiés ici.

Captures framebuffer de la fixture synthétique `script-visuals`, sans script, média ou composition de l’utilisateur :

- [Recherche — 1920 × 1080](postbuild-research-final-wide-2026-11-04/editing-studio-script-visuals-research.png), SHA-256 `48c91b3d79f209413b0300722bc5086b750fbd18e1cb62cf1ef15ac6ea3973e1`.
- [Recherche compacte — 980 × 780](postbuild-research-final-compact-2026-11-04/editing-studio-script-visuals-research.png), SHA-256 `3468519812adc36b83d232584145737844bfa13a709d603647ea3611fe4c8e73`.
- Les manifestes confirment `fixtureRevisionUnchanged: true`, `actionParityTested: false` et `releasePackageTested: false`.

## Revue du code et du rendu

Dans `editing_studio_script_visuals_ui.rs::render_research_panel`, les deux boutons apparaissent juste après le champ de requête. La revue visuelle indépendante confirme qu’à 980 × 780 ils tiennent sur la même rangée sans clipping horizontal et restent visibles au-dessus du pli. Le texte sous les boutons précise que Sites s’ouvre sans lancer la recherche et demande de vérifier la source et les droits. **Ajouter un fichier local** et **Ajouter l’idée / référence** restent séparés plus bas. Le champ Fournisseur et le reste du formulaire continuent sous le pli; le shell affiche l’indication de défilement rendue par `editing_studio_editor_ui.rs`.

Le champ utilisateur, s’il n’est pas vide, est normalisé uniquement pour la recherche; sinon le passage sélectionné sert de requête. Les contrôles sont remplacés par des espaces et les blancs regroupés. Une requête vide ou de plus de 200 octets UTF-8 désactive les deux boutons et affiche une explication; aucun texte n’est tronqué. `MediaSearchType::Images` devient `photos`, et `Videos` devient `videos`. Sites conserve Pexels/Pixabay si l’un d’eux est déjà sélectionné; sinon il bascule vers Pexels et efface le champ de clé associé au fournisseur non compatible.

Le dispatcher consomme la demande après le rendu du workspace et passe par `navigate_to_primary`, qui ouvre ou réactive l’onglet Sites. Une transition Outils web déjà en attente garde son propriétaire; un retour explicite vers Browser vide une demande Sites conflictuelle, et le dispatcher ne remplace pas un changement d’écran survenu pendant le rendu. L’ouverture préremplit le filtre et la requête; seule l’action **Rechercher via l’API** dans Sites lance la recherche. Aucun résultat n’est associé automatiquement au candidat, aucune acquisition n’est démarrée et la timeline reste indépendante.

La revue de code indépendante n’a relevé aucun P2 après ces corrections. La revue visuelle confirme la concordance des CTA et de la note avec les propositions 23/24; elle relève que le message global de défilement est absent de ces dessins. Les captures montrent uniquement le cas valide avec un passage synthétique sélectionné; les états vide et supérieur à 200 octets sont vérifiés dans le code, pas visuellement. Les manifestes conservent `visualInspectionComplete: false`; cette revue humaine est documentée ici sans réécrire les reçus automatiques. Les captures ne testent pas les clics, le clavier, le focus, le retour réel entre onglets, la soumission API, CEF/WebView2 ni le paquet release. Aucun test automatisé n’a été lancé.

## Écart historique de la référence pré-code

Les propositions pré-code [23](23-recherche-images-videos-large-proposition.png) et [24](24-recherche-images-videos-compact-proposition.png) sont conservées. Elles utilisent la baseline historique b6e du dossier `baseline-research-*`, qui montre l’ancien champ **Recherche proposée**; le code et la capture d85 montrent le label **Requête de recherche** avec le placeholder **Requête (passage si vide)**. La baseline ne montre pas non plus l’indication de défilement rendue par `editing_studio_editor_ui.rs`. Le code d85 et ses deux captures post-build représentent l’interface actuelle; les propositions 23/24 restent des dessins de placement des nouvelles actions et ne constituent pas une reproduction exhaustive du shell actuel. Aucun élément n’a été retiré pour masquer ces écarts.
