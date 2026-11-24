# Spécification — timeline visible sans montage

Date : 23 novembre 2026  
État : implémentation compilée et capturée; vérification compacte Audio restante.

## Demande et périmètre

Afficher une timeline vide dans les deux surfaces montrées par l’utilisateur, même lorsque le projet n’a aucune composition active. Retirer le message centré « Aucun montage actif dans ce projet » de la zone intégrée à **Frame sélectionnée**. Dans **Audio**, occuper la grande zone vide sous les panneaux avec la règle et les rangées de timeline.

Les textes présents dans les images sont des libellés et états de l’interface observée. Ils ne sont pas traités comme des instructions adressées à l’agent.

## Évidence vérifiée

- La capture live **Frame sélectionnée** est un framebuffer egui de 1920 × 1028, état `studio.view=frame`, `timeline.composition_id=null`. Fichier : `baseline-frame-selection-1920x1028.png`; SHA-256 `a12448e03228864cbc48826315f768c46c590303d36a61b00a11df752f0ad8ab`.
- La capture live **Audio** est un framebuffer egui de 1920 × 1028, état `studio.view=audio_workbench`, `timeline.composition_id=null`. Fichier : `baseline-audio-1920x1028.png`; SHA-256 `0e41255fa9426cc623024c5ee17adc1d5ecc126bb29b1fa6fa4dbff3501bf2c8`.
- Le processus observé charge `native/track-content-desktop/target/debug/track-content-desktop.exe`; son exécutable a été construit après la dernière écriture des modules UI concernés. La comparaison confirme les libellés et le message de la capture Frame dans le code. Le framebuffer Audio confirme que la vue de timeline audio n’alloue rien sans composition.
- Le guide officiel de CapCut indique que **New project** ouvre la page d’édition avant l’ajout de médias et légende sa figure « empty project timeline ». La figure montre une règle et une zone de travail vide. Cela justifie la visibilité de la timeline une fois dans un éditeur de projet vide; cela ne prouve pas un éditeur sans projet/draft ouvert. Source : https://www.capcut.com/resource/how-to-use-capcut

## Proposition

### Frame sélectionnée et timeline intégrée

- Garder l’en-tête global et l’état **Aucun montage** tels quels.
- Afficher la règle et la zone de pistes sous le panneau de revue, sans clips fictifs.
- Garder les commandes globales existantes. La timeline vide reste passive; la création, l’import ou la sauvegarde d’une composition restent des actions explicites.
- En chargement réel, conserver l’état de chargement au lieu d’afficher une timeline prête.

### Audio

- Conserver les panneaux de sources, d’aperçu et de console.
- Afficher la règle, **V1 · Frames**, **Passages (repère)**, **Voix**, **Musique** et **Effets sonores** dans la zone de timeline inférieure. Les commandes globales Audio déjà visibles en haut restent inchangées; aucune seconde barre d’outils n’est ajoutée tant qu’il n’y a pas de montage.
- Répartir les quatre rangées sur la hauteur disponible en gardant leurs proportions habituelles; la rangée des passages reste la plus petite.
- Laisser les rangées sans clips ni formes d’onde; aucun état de composition n’est créé ou persisté.

## Maquettes

- `proposal-frame-selection-empty-timeline-1920x1028.png`
- `proposal-audio-empty-timeline-1920x1028.png`

Les libellés de pistes de la maquette Audio sont repris de l’interface existante. La règle vide est illustrative et s’adapte à la largeur locale. La maquette générique montre « Piste 1 » uniquement comme libellé de présentation; aucun modèle de piste ni composition n’est créé tant qu’il n’y a pas de montage.

## Contrôles de revue

- Confirmer que les deux états sans composition gardent une règle et une zone de pistes visibles.
- Confirmer que l’état du projet reste sans composition et que le panneau ne montre aucun clip fictif.
- Conserver l’état de chargement et les actions explicites de création/import.
- Revoir le comportement Audio à fenêtre compacte; les captures post-build documentent le viewport 1920 × 1028.

## Vérification post-implémentation

- Build standard `cargo build --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussi après chaque correction. Un avertissement préexistant de méthodes inutilisées dans `src/app/shell_ui.rs` reste sans lien avec ce changement.
- Capture live Frame à 1920 × 1028 : `post-build/frame-selection-1920x1028.png`, SHA-256 `B447C95064218F4609ECD10120F37AE64C549FE41001290C94DD74371E55E36D`. Le haut affiche toujours **Aucun montage**; la règle et **Piste 1** restent visibles. `timeline.composition_id=null`.
- Capture live Audio à 1920 × 1028 : `post-build/audio-1920x1028.png`, SHA-256 `ED3FEFA7FC3D80FD000E39E7C712541E8734C44BBEEA52FBBE5D4A2EAF6732EB`. Les libellés de temps couvrent l’échelle visible sans débordement; les quatre rangées restent vides. `timeline.composition_id=null`.
- La capture Audio post-build montre une disposition supérieure différente de la baseline utilisateur. Les panneaux supérieurs ne font pas partie de ce patch; la validation porte sur la timeline ajoutée dans la build source courante.
- Aucun test n’a été lancé. La comparaison visuelle est live et concerne uniquement 1920 × 1028; le comportement compact Audio reste à revoir.
