# Indication visuelle des pistes masquées — 3 novembre 2026

## État

La proposition cible les clips d’une piste dont l’œil est barré dans **Montage vidéo** et **Timeline**. Elle atténue les éléments de la rangée en gris, afin que le masquage reste visible même lorsque l’aperçu ne montre pas le résultat attendu. Les clips restent affichés, sélectionnables et éditables dans la timeline. Cette proposition n’ajoute aucun contrôle.

Le changement correspondant est implémenté dans `src/app/editing_studio_composition_ui.rs` et les couleurs dans `src/app/editing_studio_theme.rs`. Le bundle de diagnostic a été reconstruit puis lancé dans le logiciel; la preuve réelle est dans [`post-build/`](post-build/README.md).

## Capture de référence et comparaison au code

- `baseline-live-1920x1028.png` est une capture du Studio natif ouvert sur **Expérience avec une bouteille Mirinda**, vue **Montage vidéo**, fenêtre 1920 × 1028 points à 100 %. Le statut Desktop donne la session `d0cc36e8-2583-497e-89ba-11ac7cfe3ae2`, la composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419` et le clip sélectionné `6528360e-20c7-4a76-bbda-53b531c3420a`. SHA-256 de la capture : `e5f407723eeac7158150957e37613145a47a8aa7acde4f632fe7b0b7125823b1`.
- La fenêtre tourne depuis `native/track-content-desktop/target/debug/track-content-desktop.exe`. Le SHA-256 de cet exécutable est `5c921ec76538ec2b0d0bf702232c2b0a5db221b4642d80139b71eb08f8de8abb`; l’exécutable a été modifié à 07:13:39 et le processus a démarré à 07:13:52 le 3 novembre. La capture correspond donc au binaire debug courant.
- La capture montre **Piste 2** sélectionnée et masquée, ainsi que **Piste 4** masquée. Les deux yeux barrés sont cyan; les vignettes de ces rangées restent colorées. Le message d’erreur du lecteur WebView2 est visible dans l’aperçu et est sans rapport avec cette proposition.
- Le code actuel confirme cet écart : `track_controls.rs` colore et barre l’œil selon `track.visible`; `paint_timeline` dessine les clips et leurs textures sans consulter cette valeur. Le fond `ROW_SELECTED` représente la piste de destination, indépendamment de sa visibilité. Dans `CompositionTrack`, `visible` est un état persistant séparé du verrouillage et de la sourdine.

## Proposition visuelle

![Maquette déterministe de pistes masquées](proposal-hidden-tracks-muted.png)

![Détail des rangées masquées dans la timeline](proposal-timeline-detail.png)

La maquette part de la capture live et ajoute une teinte ardoise légère sur les rangées masquées ainsi qu’un voile gris plus marqué sur leurs clips. Le libellé de piste et de clip s’atténue; l’œil barré reste cyan. Le contour cyan de la sélection reste visible sur le clip sélectionné de Piste 2. Aucun contenu, libellé ou contrôle n’a été ajouté ou déplacé. La composition centrale et les autres panneaux restent inchangés.

Cette image est une composition déterministe de la capture, pas une capture du code modifié. Après la première revue indépendante, la teinte des bandeaux de libellé a été réduite pour préserver leur lecture; le code peint le voile avant le texte secondaire. Le contrat détaillé est dans [`implementation-spec.md`](implementation-spec.md).

La [capture réelle post-build de la timeline](post-build/desktop-timeline-actual.png) montre le résultat dans le binaire reconstruit : Piste 1 visible conserve ses couleurs et Piste 4 masquée est atténuée.

## Revue et validation

La comparaison code/capture est cohérente : la capture montre les contrôles et clips que dessine `paint_timeline`; l’absence de teinte sur les clips masqués correspond au code actuel. La maquette conserve le shell, la navigation et le contenu du snapshot et ne change que l’apparence des deux rangées dont `visible` est faux.

La revue de code après modification n’a trouvé aucun défaut concret; elle confirme que la sélection, les badges et les interactions restent distincts dans le source. Le mode de partage n’est pas actif dans la capture de référence; son badge n’a donc pas été vérifié visuellement.

La capture post-build réelle confirme le contraste à 1920 × 1028 dans **Montage vidéo**. La capture vérifie aussi la conservation des couleurs d’une piste visible et l’œil barré de la piste masquée. Le contour de sélection et les badges de partage actifs ne sont pas présents sur cet état, donc ces combinaisons restent vérifiées par le code seulement. Le build a compilé; la suite automatisée n’a pas été lancée. Les pixels enfants WebView2 ne font pas partie de la capture egui et ne sont pas évalués ici.
