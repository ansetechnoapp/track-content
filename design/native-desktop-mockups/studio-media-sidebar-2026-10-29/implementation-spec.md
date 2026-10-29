# Panneau Médias à côté de l’aperçu

## Périmètre et tâche

Page : **Studio de montage → Montage vidéo**, panneau de composition placé immédiatement à gauche de **APERÇU DU MONTAGE**. État de référence : composition active, onglet **Médias**, un média vidéo visible.

Scénario : depuis le montage actif, consulter les médias importés, puis glisser une source sur une piste ou en importer une autre. Le résultat est visible dans la liste et dans la timeline. En cas d’erreur d’import ou de chargement, conserver les états et messages déjà fournis par l’éditeur.

La capture jointe par l’utilisateur, [target-panel-reference.png](mockup/target-panel-reference.png), est la référence exacte de la présentation demandée (422 × 400 px). Le mockup du panneau reprend ses libellés, proportions et ordre. Les autres régions de la page apparaissent uniquement dans l’image de contexte; elles ne font pas partie de cette demande.

Le contexte [page-context.png](mockup/page-context.png) place le panneau à côté de l’aperçu dans le shell natif. Il est composé depuis la maquette V3 : ce shell et les panneaux adjacents illustrent le placement, pas une nouvelle décision de présentation. L’image de référence est réduite de 422 à 420 px de large pour correspondre au bac proposé; le PNG source reste intact.

## Présentation à reproduire

- Bac gauche plafonné à **420 points** quand l’espace le permet; conserver le minimum et le repli existants dans les largeurs réduites.
- Ligne d’onglets au bord supérieur : **Séquences** sur 120 points puis **Médias** sur 100 points, sans pastille de fond. L’onglet actif est turquoise, souligné sur sa largeur par un trait de 2 points; un séparateur gris traverse le panneau au même niveau.
- Rangée suivante : **MÉDIAS DE LA COMPOSITION** à gauche et le bouton **+ Importer** aligné à droite, avec un chevron dessiné par egui et le menu existant.
- Carte média à pleine largeur utile, contour gris discret et rayon de 6 points. Vignette de 72 × 66 points, à 12 points du bord gauche; marges verticales de 6 points. Nom sur une ligne avec troncature et détails de type/durée en dessous.
- Conserver l’espace libre sous la liste. Ne pas ajouter de recherche, filtre, autre média, badge ou action.
- Reprendre les couleurs du thème courant `editing_studio_theme.rs` : surface panneau `#262626`, bordure `#404040`, texte principal `#E0E5E5`, texte secondaire `#9C9C9C`, accent `#00C1CD`.

## Correspondance avec les commandes existantes

- **Séquences** sélectionne la liste des pistes; **Médias** affiche les ressources de la composition.
- **＋ Importer** garde les choix existants : **Image fixe…**, **Vidéo source…**, **Voix off…**, **Musique…**, **Effet sonore…**.
- Une carte conserve l’aperçu de vignette, le nom tronqué, les détails et le glisser-déposer vers la timeline.
- Le sélecteur de composition quitte ce panneau dans la vue large et rejoint la barre supérieure, à côté de **Montage vidéo**. Le même ComboBox, la même sélection et les mêmes compositions restent disponibles. Les variantes compactes et **Timeline de composition** conservent leur placement actuel.

## Adaptation et états

- À largeur utile inférieure à 920 points, garder les onglets compacts **Médias / Aperçu / Inspecteur** et leurs actions existantes; le bac conserve son sélecteur de composition.
- Les états chargement, absence de montage, liste vide, erreur et liste longue restent ceux du code actuel. La référence ne représente que l’état chargé avec une vidéo.
- Aucun mouvement ni nouvelle interaction n’est proposé. Les clics, le clavier, le menu d’import, la sélection de composition et le glisser-déposer gardent leur comportement.

## Éléments de preuve

- Capture live observée via CUA avant modification : fenêtre 1280 × 800, projet réel **Expérience avec une bouteille Mirinda**, une vidéo `snaptik_7688080020069240086_v3.mp4`, aperçu, Inspecteur et timeline; statut **Enregistré**. Elle montrait le binaire `target/debug` antérieur au source actuel et n’est donc pas présentée comme capture du source courant.
- L’audit a corrigé un sélecteur de composition qui n’était pas maintenu dans l’en-tête quand la navigation n’était pas fusionnée. Le ComboBox reste disponible dans toute vue large **Montage vidéo**; les états compact et **Timeline de composition** gardent leurs emplacements.
- Le build final `native/track-content-desktop/target/debug/track-content-desktop.exe` est postérieur au source courant (source 13:57:54, binaire 13:58:23, heure locale), SHA-256 `57A3509E2F43B054AE73C2AFF190B809671BECDAD6B3353D3C6C8DC73B420DE3`. Build Cargo GUI diagnostique réussi avec 60 avertissements, aucune erreur.
- Captures post-build : [1280 × 820](postbuild/audit-1280x820.png), SHA-256 `4107D2394E889B7042443041199D2C3BD0EB41BDAE61B58B6031DF3388F58818`; [1920 × 1080](postbuild/audit-1920x1080.png), SHA-256 `66E8043D9CA1FB2631806DAB39FBE0CA347F8FDEF7522AA0C731ECD2F2B930D3`.
- Ces captures utilisent `--gui-snapshot` et des profils temporaires isolés. Le framebuffer montre trois cartes synthétiques (vidéo, image, audio), avec vignettes de remplacement, tandis que la référence montre une seule vidéo avec vignette réelle. Elles confirment la disposition et le sélecteur corrigé, pas le lecteur WebView2/CEF, les interactions de la fenêtre native ni le montage utilisateur. Les manifests indiquent que les profils n’ont créé aucun plan ni décision utilisateur. La fenêtre native inspectée pendant cet audit était lancée depuis un ancien binaire `agent-updates`; elle n’a pas été modifiée.
- `rustfmt --edition 2024 --config skip_children=true --check` sur le module modifié et `git diff --check` passent. Aucun test automatisé n’a été lancé.
