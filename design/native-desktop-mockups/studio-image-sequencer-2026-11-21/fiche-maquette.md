# Séquenceur d’images — fiche de maquette

**Statut : interface intégrée, maquettes toujours non validées visuellement.** Les maquettes sont des rendus déterministes d’états d’interface proposés. Elles ne prouvent pas à elles seules le comportement réel. Les sources intègrent maintenant le modèle, les flux de timeline, l’inspecteur et l’aperçu statique ; la capture diagnostique référencée ci-dessous ne montre toujours pas un séquenceur sélectionné.

## Référence observée

- Capture de référence : `C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/8a77134b3f26ca9fbecd4cee5827af178c31a44efe7d9a99648d197114aecf8a.png` (1280 × 820, SHA-256 `2b96ffeb07929a164c0015083dcfc520ee8dc55c0e0b1438b5dd84828bb3d881`). Elle montre l’écran Montage vidéo avec Médias, Importer, Habiller en B-roll, l’aperçu, Détails et la timeline existante.
- Le binaire `target/debug/track-content-desktop.exe` est plus récent que les sources composition, rush et template relevées lors de l’inspection. Cela ne prouve pas que ce binaire a été compilé depuis ces sources exactes, ni que la capture en provient. La correspondance build-sources reste inconnue.
- Les maquettes mesurent 1280 × 846 : bandeau d’avertissement de 26 px puis une zone d’interface de 1280 × 820. La capture et son fond de page viennent de la capture de référence. Les sélections, slots, libellés de démonstration, valeurs et modifications de timeline ajoutés sont synthétiques.

## Comparaison avec un build corrélé

- Capture diagnostique : [capture-montage-video.png](verification-2026-11-22/capture-montage-video.png), 1280 × 820, SHA-256 `38a9f4b12b0f829802ca433ade5e38ea793496f3341906df03819967a9eef894`.
- Binaire `gui-diagnostics` : SHA-256 `f0ea8d6997906b9406985cc7f1fa66f5e9caf37faf21df65d9d66ef05ef597a9`. Le script de build a comparé 266 sources Rust et fichiers Cargo avant/après compilation ; le relevé après capture ne contient aucun écart. Le manifeste est dans [snapshots.json](verification-2026-11-22/snapshots.json) et les hashes dans [source-hashes.json](verification-2026-11-22/source-hashes.json).
- La fixture `composition` affiche le vrai shell en trois colonnes, le panneau Médias, l’aperçu, l’inspecteur Texte et la timeline avec vidéo, image, texte et audio. Le nouveau bouton violet « Séquenceur » est visible dans la barre de timeline.
- Le panneau Médias ne montre pas de séquenceur sélectionné. Cette fixture ne permet donc pas de valider visuellement l’inspecteur dédié, les cellules micro ou leurs poignées. Le code les intègre et les contrôles automatisés passent, mais le rendu observé ne les prouve pas visuellement.
- Les maquettes restent des propositions : elles gardent le shell observé et illustrent davantage d’options que l’interface active. Le remplacement d’un slot par glisser-déposer depuis Médias et la création depuis la sélection sont maintenant raccordés ; une capture dédiée reste nécessaire pour valider l’aspect final du mode micro.

## États livrés

| Image | État illustré | Réel / synthétique |
|---|---|---|
| [maquette-mise-en-page.png](maquette-mise-en-page.png) | Séquence sélectionnée, neuf mises en page et clip macro lisible | Page/fond réel ; séquence, options et slots synthétiques |
| [maquette-rythme-slots.png](maquette-rythme-slots.png) | Cadence, durée, liste ordonnée, cadrage, remplacement, suppression et déplacement des slots | Synthétique |
| [maquette-rythme-voix.png](maquette-rythme-voix.png) | Synchronisation sur la narration et commande d’alignement | Synthétique ; disponibilité et règles de synchronisation à confirmer |
| [maquette-style.png](maquette-style.png) | Mouvement, transition, traitement et couleur d’accent | Synthétique ; le contrôle d’intensité est une proposition d’interface |
| [maquette-sequenceur-micro.png](maquette-sequenceur-micro.png) | Dépliage en micro-clips, règle temporelle et poignées de bord | Synthétique |
| [maquette-entree-medias.png](maquette-entree-medias.png) | Sélection multiple dans Médias et création avec options de mise en page/cadence | Fond réel ; sélection et menu de création synthétiques |
| [maquette-menu-plus.png](maquette-menu-plus.png) | Entrée « Séquenceur d’images » proposée dans le menu + | Fond réel ; nouvelle entrée et état ouvert synthétiques |
| [maquette-sequenceur-vide.png](maquette-sequenceur-vide.png) | État vide après insertion depuis +, avec ajout d’images / collage | Synthétique ; durée initiale de 1 s proposée, non établie par le modèle |

Le script déterministe est [render-mockup.py](render-mockup.py). Il dessine les ajouts avec les polices Segoe UI et DejaVu Sans, sans dépendre d’un état runtime. Les captures rendent désormais lisibles le clip macro, le libellé, les glyphes, le mode micro et ses poignées, ainsi que les deux entrées Médias et +.

## Relevé des contrôles représentés

- **Création depuis Médias :** cases de sélection des images, nombre sélectionné, mise en page, cadence, durée calculée et action de création. Le scénario de démonstration prend 12 images à 0,50 s chacune, soit 6 s.
- **Création depuis + :** entrée de menu, ajout d’images et collage dans un séquenceur vide.
- **Inspecteur de mise en page :** le modèle nomme neuf choix. Sept layouts statiques sont actifs (`FullBleed`, `DetailPair`, `CollageThree`, `SplitCompare`, `Filmstrip`, `AnnotatedCard`, `TimelineAxis`) ; `ProofStats` et `RevealCta` restent indisponibles car leurs données métier ne sont pas modélisées.
- **Rythme et slots :** cadence fixe de 0,25 à 3,00 s, durée, distribution égale, voix et marqueurs ; réordonnancement, libellé, cadrage Cover/Contain, remplacement, suppression, ajout et minutage manuel.
- **Style et timeline :** seuls les styles neutres et statiques sont exposés actuellement ; mouvement, transition et traitement restent bloqués par les moteurs de rendu. Le clip macro, ses vignettes mises en cache, le dépliage, les libellés de slot et les poignées de frontière sont intégrés.

## Décisions et points d’intégration

- Garder le shell trois colonnes et les interactions/tokens existants du Studio ; distinguer la séquence macro par un accent violet et les slots par une piste dépliée.
- La source de modèle dédiée est présente dans [image_sequencer.rs](../../../native/track-content-desktop/src/editing_studio/image_sequencer.rs:86), avec quatre modes de rythme, neuf mises en page, cadences bornées et slots. [Composition](../../../native/track-content-desktop/src/editing_studio/composition.rs:560) porte `image_sequencers`.
- L’inspecteur dédié est dans [editing_studio_sequencer_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_sequencer_ui.rs), le panneau Médias et sa création par sélection dans [editing_studio_composition_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs), et l’entrée + dans [editing_studio_rush_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_rush_ui.rs). Le dépôt d’une image sur un slot existant le remplace dans une action undoable.
- Le modèle possède un style de mouvement mais aucun champ numérique d’intensité : le slider illustré nécessite une décision d’intégration ou son retrait. La durée initiale de 1 s de l’état vide est également une valeur de maquette, alors que le modèle fixe une cadence par défaut de 0,5 s.

## Écarts et limites

- Aucune maquette ne constitue une revue UI validée : la capture de référence a une corrélation de build documentée, mais elle ne contient pas d’état séquenceur dédié.
- Les captures des états Médias, menu +, inspecteur sélectionné, séquence vide et micro-clips sont synthétiques ; seules la capture/fond de page et les contrôles déjà visibles dans l’écran de référence sont observés.
- La sélection multiple, le flux de création, l’inspecteur dédié, le dépliage et les poignées ne sont pas démontrés dans une capture de l’application. Les tests vérifient les mutations et les projections statiques, mais ne remplacent pas cette revue visuelle.
- Accessibilité clavier, navigation focus, DPI/scaling, scroll aux tailles plus petites, états d’erreur, clips longs, synchronisation sur voix/marqueurs et capture réelle du séquenceur restent à vérifier. Les modes voix et marqueurs ainsi que le rendu Pixi/HyperFrames disposent de contrôles automatisés ciblés.
- Le code Rust et les moteurs de rendu ont été modifiés. Les 24 tests Rust ciblés et les 69 tests Node passent, et `cargo check --tests` réussit. La suite Cargo complète compte 1 337 tests réussis et 4 ignorés ; 2 tests Script Visuals échouent parce que leurs sous-processus demandent des verrous `project-write:<id>` absents du bail Cargo parent. Ce conflit de bail est conservé comme limite, sans contourner le scheduler. Aucun README partagé n’a été modifié.
