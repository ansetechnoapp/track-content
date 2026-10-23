# Studio de montage — proposition Texte/Audio — 19 octobre 2026

## Proposition visuelle — code livré, revue egui effectuée

L’utilisateur demande que **Texte/Audio** remplace l’entrée **Frames de conception** dans la navigation, après déplacement de cette dernière dans **Frame sélectionnée**. Il a rejeté le premier résultat parce que la vue ouvrait des modules existants. Cette proposition en fait un espace de montage attaché à une composition : texte et narration éditables, sources audio avec forme d’onde, inspecteur de l’élément sélectionné, aperçu et playhead partagés avec la Timeline.

La capture jointe par l’utilisateur représente l’état existant du Studio; ses libellés et le contenu du projet sont des éléments visuels de référence, pas des instructions de conception. Les remarques de `project/00000009/users.md` et son storyboard ne sont utilisées que comme données de ce projet. Elles ne définissent pas le comportement générique de tous les projets.

## Sources vérifiées

- Capture réelle du projet **Une minute pour commencer**, avant déplacement de la planche : [Frame sélectionnée, 1920 × 1028](../studio-text-audio-2026-10-19/baseline-live-1920x1028.png).
- Capture native du code après retrait du hub, build diagnostique non activé `fc681990f02064010e6b14f643b828231b0b83fab63be91da3a7a3eec722b115`, exécutable SHA-256 `20c7802e079e4a7ffbb54c43d53652823c7050193ab9c7bc0e44d254226856a9` : [large](../studio-text-audio-2026-10-19/post-cancellation/frame-review-1920x1028.png) et [compacte](../studio-text-audio-2026-10-19/post-cancellation/frame-review-980x780.png). Le profil est isolé et sans projet enregistré; l’erreur de fixture est attendue et n’est pas une donnée de production.
- Captures natives de **Texte/Audio**, build `gui-diagnostics` et Composition de fixture persistée avec vidéo, titre et voix synthétiques : [1920 × 1028](post-build-reviewed-1920x1028-v2/editing-studio-text-audio.png) et [980 × 780](post-build-reviewed-980x780/editing-studio-text-audio.png). Les manifests de capture sont dans les mêmes dossiers.
- Capture de **Frame sélectionnée** sur une fixture vide : [le bouton Frames de conception est dans l’en-tête du panneau de frame](post-build-reviewed-frame-1920x1028/editing-studio-frame.png).
- Code observé : `app/editing_studio_ui.rs::editing_studio_screen`, `app/editing_studio_editor_ui.rs::render_editor_workspace`, `editor_timeline_ui` et `paint_timeline`, `app/editing_studio_design_ui.rs::frame_panel_ui` et `comments_panel_ui`, `editing_studio/workspace.rs::Workspace`, `editing_studio/store.rs`, `editing_studio/design.rs` et `editing_studio/media.rs`.
- Le storyboard du projet de référence organise paroles, scène visuelle et repères sonores dans le temps. `Info.md` confirme une voix approuvée de 59,64 s. Le registre a été vérifié le 19 octobre en lecture seule : 11 dossiers, parité Desktop/Studio-D1, **synchronisé**.

## Comparaison avec l’existant

Les captures post-annulation montrent le bouton **Frames de conception** dans l’en-tête de la frame et les trois vues toujours implémentées (**Frame sélectionnée**, **Lecteur vidéo**, **Timeline**). La capture réelle fournie par l’utilisateur établit le contexte projet et la présentation générale. L’ancienne capture post-build du hub n’est pas utilisée comme référence.

Les quatre images ci-dessous conservent la barre de titre, le projet actif, le bandeau du Studio, la palette et la navigation. La nouvelle barre place **Texte/Audio** à l’ancien emplacement de la planche. Dans cette vue, le panneau de commentaires est remplacé par un inspecteur de composition; les deux panneaux de commentaires existants restent attachés à leurs flux de revue respectifs. Les images restent une proposition de mise en page : leur storyboard est illustratif et diffère de la liste de clips réellement livrée.

## État de l’implémentation

Le Studio possède maintenant un modèle persistant **Composition**, les vues **Texte/Audio** et **Timeline** partagent ses clips et son playhead, les imports ajoutent des médias au montage, l’aperçu utilise PixiJS/WebGL 2, et l’action de rendu encode en H.264 puis ajoute une version vérifiée à **Rendus**. La disposition exacte diffère de certaines images : le panneau gauche présente les compositions et clips plutôt qu’une hiérarchie de scènes storyboard. Le texte est statique; aucune génération automatique de voix ou d’animation de captions n’est fournie.

`cargo check` et `cargo build --features gui-diagnostics` ont réussi. Les captures natives de la vue ont été examinées aux tailles large et compacte; elles confirment la navigation et la visibilité de la Timeline complète. Le diagnostic utilise un profil temporaire et des médias synthétiques, sans projet utilisateur. Le framebuffer egui ne contient pas les pixels de la fenêtre enfant WebView2 : le rectangle noir et « Préparation des médias… » dans ces images ne prouvent ni ne réfutent la lecture réelle. Aucun export MP4 de bout en bout ni test fonctionnel automatisé n’a été lancé; la lecture et l’export restent à qualifier dans une session live.

La vignette d’aperçu reprend la frame existante du projet. Le texte et les plages de scène visibles viennent du storyboard. Les pistes, poignées et formes d’onde de la maquette sont illustratives : elles ne représentent pas le contenu d’une Composition réellement enregistrée dans cet écran. Les captures natives distinctes montrent le rendu d’une Composition synthétique persistée. Le badge **MAQUETTE · PISTES ILLUSTRATIVES** signale la nature illustrative de l’image.

## Maquettes

### Texte sélectionné

![Texte sélectionné, fenêtre 1920 × 1028](text-selected-1920x1028.png)

![Texte sélectionné, fenêtre compacte 980 × 780](text-selected-980x780.png)

### Audio sélectionné

![Audio sélectionné, fenêtre 1920 × 1028](audio-selected-1920x1028.png)

![Audio sélectionné, fenêtre compacte 980 × 780](audio-selected-980x780.png)

Le générateur déterministe est [compose_mockup.py](compose_mockup.py). Les comportements réels et les écarts de la tranche livrée sont documentés dans [implementation-spec.md](implementation-spec.md). Les images restent une proposition visuelle, pas une validation du comportement natif ou WebView2.
