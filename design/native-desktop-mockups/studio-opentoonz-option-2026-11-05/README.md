# Option OpenToonz dans Montage vidéo

**Date : 5 novembre 2026**  
**Écran :** Studio de montage natif → Montage vidéo → Médias → menu **+ Importer**  
**Maquette pré-code :** [`mockup/montage-opentoonz-import-menu.png`](mockup/montage-opentoonz-import-menu.png)  
**Baseline live :** [`baseline/montage-media-import-menu.png`](baseline/montage-media-import-menu.png)

## Tâche et choix

Depuis **Montage vidéo**, l’utilisateur doit pouvoir rejoindre les actions de rendu OpenToonz déjà enregistrées sans les chercher dans le catalogue général. Le menu **+ Importer** est le point d’entrée observé pour ajouter une source à ce montage. La nouvelle ligne **OpenToonz…** reste dans ce groupe et ouvre l’action de précontrôle existante dans une nouvelle page **Scripts agents**. La page Studio reste ouverte dans son onglet.

Cette ligne lance un précontrôle en lecture seule, jamais le rendu. Le rendu reste l’action distincte `opentoonz.render`, avec vérification de plan et confirmation Desktop fraîche dans **Scripts agents**. Si une action Script est déjà en attente ou en cours, le clic est refusé avec une notice dans le Studio.

## Code et capture avant modification

La capture a été prise dans la fenêtre Desktop live par `agent-control.mjs snapshot` (`session_id` `11001cf2-9186-45cf-a0fa-2fa8f7a14c6f`), à **1920 × 1028**, **1 px/point**, sur **Les mots prennent le rythme**, vue `montage_video`, onglet **Médias**. La timeline était non modifiée et l’importateur était ouvert. Le SHA-256 du PNG de départ est `de0b5b871f871e24e6ce20d292901677dc7fdb8df6ac977d2d3dedc21efbe8f9`.

Dans la capture, le menu affiche **Image fixe…**, **Vidéo source…**, **Voix off…**, **Musique…**, **Effet sonore…**. Le code courant dans `native/track-content-desktop/src/app/editing_studio_composition_ui.rs::composition_import_menu` affiche ces cinq mêmes entrées dans le même ordre. Les entrées média sont désactivées quand la piste active est verrouillée. L’option OpenToonz ne modifie pas la piste et ne sera pas soumise à ce verrou; elle reste indisponible tant qu’un script attend ou tourne.

La maquette reprend le même écran et les mêmes commandes. Elle ajoute **OpenToonz…** après **Vidéo source…**; les quatre entrées restantes conservent leur libellé et leur ordre. La fenêtre native courante n’intègre pas encore ce changement de code et n’a pas été reconstruite pour cette conception.

## Contrat d’implémentation

- Clic ou activation clavier sur **OpenToonz…** ferme le menu et ouvre/focalise un onglet **Scripts agents**.
- L’action `opentoonz.preflight` est sélectionnée; l’utilisateur fournit `localProjectId` et `manifestPath`, puis démarre le précontrôle depuis son formulaire existant.
- La page Scripts agents réutilise le plan allowlisté, l’approbation Desktop, l’annulation et le suivi déjà implémentés. Le bouton du Studio n’exécute pas directement une commande.
- Une action Script active, une confirmation en attente ou un précontrôle en cours bloque la navigation et affiche une notice dans le Studio.
- Le montage, la sélection, le curseur et les clips ne sont pas modifiés. L’utilisateur revient par l’onglet Studio déjà ouvert.

## Raccord avec le panneau Médias

Le menu **+ Importer → OpenToonz…** reste un raccourci vers le précontrôle. La carte **Animation de personnage · OpenToonz** dans **Montage vidéo → Médias** expose le parcours complet : précontrôle, rendu enregistré et import du WebM produit. Les boutons de précontrôle et de rendu ouvrent **Scripts agents**, qui conserve les champs `localProjectId` et `manifestPath`, le plan d’action et la confirmation Desktop.

Le runner conserve les PNG validés et fabrique un WebM VP9 avec canal alpha décodable. **Importer le rendu WebM** n’accepte que le conteneur WebM VP9 déclaré avec alpha et sans piste audio. Le Studio copie le fichier dans les médias du montage et insère un clip sur une nouvelle piste supérieure **Personnage**, aligné sur la tête de lecture. Le canevas final reste opaque et compose la transparence du personnage sur les pistes inférieures.

La séquence PNG n’est pas importée comme une suite de clips; le WebM est l’unité animée de montage. Le contrôle vérifie que le canal alpha existe et se décode, mais ne juge pas si le fond de la scène OpenToonz est réellement transparent. L’aperçu de l’alpha dans le bundle livré reste à qualifier sur un rendu réel.

## Implémentation et vérification après code

Le code relie le raccourci de menu, la carte Médias, les actions Scripts agents et l’import WebM sur une piste **Personnage**. Le runner OpenToonz assemble le WebM et en vérifie les métadonnées ainsi que le décodage alpha avant de rapporter le rendu comme terminé. Aucun rendu d’une scène réelle n’a été lancé pendant cette intégration.

La compilation `cargo build --locked --offline --jobs 1 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop-agent-update` a réussi le 5 novembre 2026. L’exécutable produit a le SHA-256 `33D3B2BD928C19E2C50C64B8CEF1F10E5D930063EE9A3BEC6B128554B88C66A1`. `rustfmt --edition 2024 --check` passe sur les fichiers modifiés de raccord UI et d’import; `git diff --check` passe sur les chemins modifiés pour cette intégration. Aucun test automatisé n’a été lancé.

La capture diagnostique `editing-studio-montage-video` n’a pas abouti : son profil isolé sous TEMP échoue pendant la migration SQLite, avec l’erreur `index studio_script_visual_operations_project already exists` dans `storage.rs`. Le profil temporaire a été supprimé; aucune base live n’a été utilisée. La fenêtre Desktop déjà ouverte n’a pas été reconstruite ou remplacée. Le clic natif et l’aperçu du WebM alpha restent donc à qualifier; la capture live et la maquette ci-dessus sont des références avant code.

## Revue de la maquette

Comparaison à taille réelle : le bouton **+ Importer** garde sa position, les six choix sont lisibles dans un menu unique, et l’option est placée immédiatement après la source vidéo à laquelle son résultat se rattache le plus naturellement. La capture est large uniquement. Le même menu est partagé avec la variante compacte dans le code; son rendu étroit et le focus clavier restent à vérifier après compilation. Aucune métrique d’usage ou observation utilisateur ne justifie une affirmation de gain d’efficacité.
