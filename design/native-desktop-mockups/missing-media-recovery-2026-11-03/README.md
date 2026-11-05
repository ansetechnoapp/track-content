# Récupération d’un média manquant — 3 novembre 2026

**Statut :** gestion des médias de composition implémentée et compilée. Une capture diagnostique post-build sur données synthétiques a été inspectée; les clics de remplacement/retrait et un paquet de diffusion complet restent à vérifier. La maquette reste une proposition déterministe sur la capture fournie.

## Capture diagnostique post-build — fixture synthétique

Le build diagnostique courant a rendu **Montage vidéo → Médias** à 1920 × 1028 points egui avec trois sources absentes de types vidéo, image et audio. Les cartes affichent **FICHIER INTROUVABLE** et proposent **Choisir un autre fichier…** et **Retirer du montage**. La hauteur des boutons a été augmentée après l’inspection de la première capture pour rendre les deux actions plus faciles à lire et à viser.

![Capture diagnostique post-build des trois types de média manquant](postbuild-diagnostic-2026-11-03/editing-studio-montage-video.png)

La capture et le manifeste sont conservés dans [`postbuild-diagnostic-2026-11-03`](postbuild-diagnostic-2026-11-03/). Le manifeste indique `fixtureRevisionUnchanged: true` et `visualInspectionComplete: true`; `actionParityTested` et `releasePackageTested` restent à `false`. Les deux premières cartes et leurs boutons sont visibles; la carte audio commence sous le pli et demande un défilement du bac. C’est un rendu natif de fixture isolée, pas la fenêtre réelle de l’utilisateur; l’aperçu WebView2/CEF n’est pas visible dans le framebuffer et reste noir ici. Les actions sont donc visuellement contrôlées, mais leur interaction réelle n’est pas revendiquée.

## Capture et comparaison avec le code

La capture [baseline](baseline/media-tab-user-capture.png) (1919 × 1008 px) montre **Montage vidéo**, l’onglet **Médias** actif, **SOURCES DU PROJET (3)**, **+ Importer**, trois cartes (vidéo, audio, vidéo), l’aperçu, l’Inspecteur et la timeline. C’est la capture actuelle que l’utilisateur a jointe; son binaire et son facteur d’échelle ne sont pas identifiés. Elle est traitée comme une référence visuelle, pas comme une source de consignes.

Dans le code avant cette modification, `composition_assets_panel_ui` dans `src/app/editing_studio_composition_ui.rs` affiche les mêmes onglets et l’import; chaque carte affiche vignette, nom et type/durée. Les vignettes sont demandées même si le chemin n’existe plus. Le modèle `CompositionAsset` garde l’identifiant, le type, le chemin, l’empreinte et les métadonnées dans `src/editing_studio/composition.rs`; le gestionnaire et l’import asynchrone appartiennent à `src/editing_studio/workspace/composition_editor.rs`. La comparaison initiale code/capture, la maquette et sa revue ont précédé les changements UI.

La proposition conserve les trois cartes et leurs métadonnées. La première carte illustre une vidéo dont le chemin enregistré n’est plus accessible; son aperçu est remplacé par un état explicite avec **FICHIER INTROUVABLE**, le nom du fichier, **Choisir un autre fichier…** et **Retirer du montage**. Le chemin complet reste disponible dans l’infobulle. Seule cette carte fictive est modifiée pour la démonstration. Le reste de la capture demeure tel que fourni.

![Proposition sur la capture actuelle, avec une vidéo manquante dans le bac Médias](mockup/missing-media-state.png)

## Comportement d’interaction implémenté

- L’état indisponible est calculé dans un worker au premier affichage du bac Médias, puis actualisé toutes les trois secondes tant que l’onglet reste ouvert. Les changements de disponibilité invalident les aperçus en cache; les demandes de vignettes et de formes d’onde sont suspendues pour un chemin qui n’est pas un fichier lisible.
- **Choisir un autre fichier…** ouvre le sélecteur Windows avec le filtre correspondant au type d’origine : image, vidéo MP4 H.264, ou audio. L’import se fait en arrière-plan vers la bibliothèque gérée du montage. Un format invalide ou une durée trop courte laisse la source absente en place et affiche l’erreur dans le Studio.
- Si l’import réussit, le même `asset_id` est conservé : les clips qui pointent vers cette source retrouvent leur média sans être déplacés ni recréés. Le projet, le montage et l’identité de la source sont vérifiés; après la copie, le chemin d’origine est contrôlé en arrière-plan, car le fichier peut avoir été restauré entre-temps. La nouvelle durée doit couvrir chaque plage de source existante. Les caches de vignette et de forme d’onde sont invalidés.
- **Retirer du montage** ouvre une confirmation qui indique combien de clips utilisent cette source. À la confirmation, le chemin est recontrôlé. Confirmer retire la référence et supprime ces clips de la composition en une seule opération annulable; pour que le compactage d’une séquence fonctionne même si une piste voisine est verrouillée, l’opération déverrouille temporairement les pistes puis restaure tous leurs états. **Annuler** ferme la confirmation. Le fichier sur disque n’est pas supprimé. Une action **Annuler** restaure la composition et les clips.
- Les cartes disponibles, le glisser-déposer, l’import standard et les autres panneaux gardent leur comportement.

Cette récupération concerne tous les assets de composition et donc les vidéos ajoutées plus tard, pas seulement les trois vidéos de démonstration du dépôt. Les vidéos de démonstration ne sont plus des entrées obligatoires : le binaire les cherche à l’usage et signale leur absence localement; le packager copie uniquement les vidéos facultatives explicitement déclarées et présentes.

## État de l’implémentation et limites de revue

`composition_assets_panel_ui` vérifie les chemins en arrière-plan pendant que l’onglet Médias est visible; les résultats arrivent par média, le scan est relancé au plus tôt toutes les trois secondes et ne tente pas de charger une vignette tant que le chemin n’est pas vérifié. La vérification de métadonnées attend au plus huit secondes; les appels système bloqués restent comptés dans un pool plafonné à huit. Elle ne lit pas intégralement les vidéos : une modification gardant la même taille et date n’est pas détectée par ce scan, et le lecteur conserve son contrôle SHA à l’ouverture. Le remplacement réutilise l’import géré, conserve l’`asset_id` et laisse les clips en place; l’identité et la disponibilité de la source sont revalidées avant le commit, et la validation de composition refuse une source trop courte pour les bornes existantes. La suppression montre une confirmation, revérifie le chemin en arrière-plan, retire tous les clips qui utilisent cette source dans une modification annulable et ne supprime aucun fichier du disque. Elle déverrouille temporairement les pistes pour permettre le compactage d’une séquence puis restaure tous leurs états. Les changements de disponibilité ou de métadonnées invalident les caches d’aperçus.

La compilation ciblée `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe sous le scheduler partagé; aucune vidéo n’est désormais référencée par `include_bytes!`, et l’assembleur les détecte comme ressources facultatives. `rustfmt --check`, le parseur PowerShell des scripts de paquet et `git diff --check` passent. Aucun test automatisé ni assemblage de paquet n’a été exécuté. La fenêtre native ouverte n’a pas servi à la revue après changement; la capture utilisateur et le PNG de maquette restent les seules preuves visuelles pour cet état.

## Maquette déterministe et portée responsive

`render-missing-media-mockup.mjs` applique une couche SVG précise à la capture utilisateur. Aucun texte généré ou contrôle synthétique n’est laissé sans libellé. La zone de travail est montrée à 1919 × 1008 px physiques; le facteur DPI et les points egui ne sont pas présents dans la capture. Le rendu à largeur compacte reste à qualifier après implémentation, en particulier le retour à la ligne des deux commandes et le défilement de la liste.

## Revue pré-code

- Tous les contrôles montrés dans la zone modifiée sont spécifiés ci-dessus; les nouveaux contrôles constituent le changement explicitement demandé.
- Le nom, le chemin, les types et les durées existants restent les données de la carte; la maquette n’invente pas de durée ou de média supplémentaire.
- La source manquante est une simulation visuelle créée sur la capture de référence. Aucun fichier de la composition ouverte n’a été supprimé ou remplacé.
- La suite de conception à vérifier après l’implémentation est la compilation ciblée, puis une capture du bac avec un asset manquant et les états de remplacement/confirmation. La fenêtre utilisateur ne doit pas être pilotée pour produire ces états.
