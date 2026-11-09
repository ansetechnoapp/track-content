# Effects — bibliothèque d’effets de clip dans Montage vidéo

État : Effects est déplacé vers **Montage vidéo** et raccordé aux clips vidéo/image. La build diagnostic et les captures large/compact sont réalisées. L’interface et les contrôles sont visibles; le framebuffer diagnostic laisse toutefois le lecteur noir, donc le rendu des pixels de l’effet n’est pas validé visuellement.

## Décision

« Effects » est une bibliothèque vidéo de **Montage vidéo**. L’ancien onglet de Texte & audio réutilisait le catalogue d’animations de texte et proposait de les prévisualiser puis de les appliquer; ce n’est pas le modèle d’un panneau d’effets vidéo. Le nouvel onglet travaille depuis un clip sélectionné dans la timeline, applique un filtre non destructif sur ce clip, et en expose les réglages dans l’Inspecteur. Le lecteur partagé reflète le montage courant.

Dans Texte & audio, conserver Script source, Skills et Bibliothèque; les Skills restent des propositions destinées à l’agent. Les partitions ne sont ni renommées ni déplacées par cette correction.

## Recherche officielle — 6 novembre 2026

1. [DaVinci Resolve — Edit](https://www.blackmagicdesign.com/products/davinciresolve/edit) distingue la bibliothèque Effects & Transitions : on glisse un effet sur le clip, puis règle ses paramètres dans l’Inspecteur. Une transition cible la coupe entre deux clips. Les Adjustment Clips couvrent plusieurs plans sur une piste supérieure.
2. [CapCut — Effects not applying](https://www.capcut.com/help/effectss-not-applying-in-capcut) indique que les effets nécessitent une cible/classement de piste cohérent et que le curseur doit se trouver dans la plage d’un effet sur piste. Cela montre l’importance du contexte de clip et de la durée dans un modèle à calque d’effet.
3. [Adobe Premiere — Apply effects](https://helpx.adobe.com/premiere/desktop/add-video-effects/apply-video-effects/apply-effects.html) organise les effets par panneau, les applique à un clip de montage et permet de les lire dans le moniteur. [Effect Controls](https://helpx.adobe.com/premiere/desktop/add-video-effects/apply-video-effects/about-effect-controls-panel.html) regroupe les réglages des effets du clip sélectionné.

Adaptation Track Content : sélectionner un clip, ajouter un filtre qui s’applique à toute sa durée, puis le régler ou le retirer dans l’Inspecteur en regardant le montage. C’est utile pour styliser ou corriger un plan sans modifier son média source. Les effets avec leur propre durée, les transitions et les traitements partagés sur plusieurs plans nécessitent des objets temporels distincts; ils ne sont pas simulés par cette bibliothèque.

## Comparaison code/capture avant maquette

- Dans le code actuel, `editing_studio_text_audio_ui.rs::script_panel_header` expose **Effects** dans Texte & audio; le clic ouvre `text_motion_templates_contents`, qui rend des modèles de mouvement typographique et un aperçu/appliquer. La capture fournie par l’utilisateur montre cette même UI.
- La capture live Montage vidéo `f0f6c65e99d2298c437fb707ceab4baa2536dfa662fb02659994003958d820c1.png` correspond au panneau gauche **Séquences / Médias / Bibliothèque**, à l’aperçu partagé, à l’Inspecteur et à la timeline. `composition_workspace_panel` possède ces trois destinations mais aucun panneau Effects. Elle montre une composition sans médias vidéo sélectionnés; le lecteur est noir dans la capture OSR.
- Le moteur Pixi actuel expose des sprites vidéo/images; le runner HyperFrames produit des calques `<video>` et `<img>`. Aucun filtre de clip n’est stocké dans `Composition` à la baseline. La maquette propose le nouveau comportement; elle ne l’attribue pas à l’état live.

## Maquette et preuve

- Source de structure : capture live Montage, dimensions physiques 1920 × 1028.
- Source illustrative : image vectorielle de laboratoire générée par le script de maquette; toutes les données de clip et de filtre sont synthétiques.
- Image : [Effects clip sélectionné — 1920 × 1028](./effects-video-selected-1920x1028.png)
- Générateur déterministe : [render_mockup.py](./render_mockup.py)
- Contrat d’implémentation : [implementation-spec.md](./implementation-spec.md)

## Implémentation source — 6 novembre 2026

- **Placement :** catalogue Effects dans le panneau gauche de **Montage vidéo**; sélecteur compact Effects dans cette même vue. Le panneau n’est pas proposé dans **Texte & audio** ni par les commandes latérales de **Timeline**.
- **Parcours :** sélectionner une vidéo ou une image dans la timeline, ajouter un effet depuis la bibliothèque, voir le résultat dans le lecteur partagé, puis activer, régler ou supprimer l’effet dans l’Inspecteur.
- **Modèle :** pile non destructive attachée par identifiant de clip à la composition, conservée avec les modifications et copiée lors des coupes simples et ripple. Le modèle refuse deux effets du même type sur un clip; leurs intensités se règlent dans l’Inspecteur. Les effets ne créent pas une plage séparée.
- **Moteurs :** le manifeste du lecteur partagé transmet maintenant `clipEffects` au renderer Pixi/WebGL; HyperFrames reçoit aussi la pile pour l’export. Les trois filtres sont Noir et blanc, Sépia et Flou gaussien, avec une intensité de 0 à 100 %. La correspondance pixel à pixel entre les moteurs n’a pas été vérifiée.
- **État compact :** le sélecteur existant est utilisé sous le seuil local egui (`available_width() < 920.0`); Bibliothèque reste une commande distincte.
- **Build :** `Build-AgentUpdate.mjs --diagnostics` a terminé avec succès. Bundle `4aa4e4677bf32b76acdb810b4c969b409e64f3b5fbf0cefa4436942bed07b0fb` (`fdfcfce68d786f4253c7d3e4fe4a6ea4869482b22c3661e48cfba4e3c67f32cf`). Le raccourci n’a pas été activé.
- **Captures :** [Montage vidéo large](./postbuild/diagnostic-wide-final-2/editing-studio-montage-video.png) et [vue compacte](./postbuild/diagnostic-compact-final-2/editing-studio-montage-video.png). Les manifestes confirment `fixtureRevisionUnchanged: true`.
- **Revue visuelle :** Effects est au bon endroit; le clip ciblé, son badge FX, son effet activé, son intensité et sa suppression sont visibles. Le lecteur reste noir dans ces captures, même avec le média synthétique du dossier de diagnostic; elles ne prouvent donc pas l’image filtrée dans le lecteur.
- **Vérification :** aucune suite de tests n’a été lancée. La capture est isolée dans des profils synthétiques temporaires; aucun montage utilisateur n’a été modifié.

La maquette est un document de conception, pas une capture du logiciel. Les données de clip et l’effet à 85 % sont synthétiques; l’illustration ne provient pas du montage ouvert.
