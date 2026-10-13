# Studio de montage — proposition d’atelier d’édition

**12 octobre 2026 · maquettes de conception, pas capture du logiciel.** Cette proposition compare le Studio natif avec les captures HyperFrames fournies. Elle reprend leur organisation claire en bibliothèque, aperçu, commentaires et timeline, avec les couleurs et le shell Track Content. Les noms de séquences, médias, rendus, valeurs de lecture et remarques affichés sont synthétiques; le nom du projet vient de la capture utilisateur.

## Maquettes

- [Compositions et timeline multipiste — 1600 × 1000](studio-pro-composition-1600x1000.png)
- [Bibliothèque Assets — 1600 × 1000](studio-pro-assets-1600x1000.png)
- [Rendus et versions existants — 1600 × 1000](studio-pro-rendus-1600x1000.png)
- [Disposition compacte — 980 × 680](studio-pro-compact-980x680.png)
- [Spécification d’implémentation](implementation-spec.md)
- [Script déterministe qui dessine les maquettes](render_mockups.py)

## Comparaison vérifiée

Le Studio natif reste centré sur la **présentation et l’annotation de rendus**. Sa liste de versions, son lecteur, ses commentaires et sa timeline de repérage existent dans `native/track-content-desktop/src/app/editing_studio_ui.rs` et `src/editing_studio/`. La nouvelle structure reprend la bibliothèque à onglets, l’aperçu et la timeline multipiste de cette proposition. Côté données, la timeline sait naviguer dans le temps, déplacer la tête de lecture, ouvrir les commentaires et afficher le rendu sélectionné comme un segment en lecture seule; elle ne compose pas de séquences ni de clips.

La capture actuelle du build `gui-diagnostics` à [1280 × 820, projet sans rendu](../studio-de-montage-2026-10-11/bottom-panel-overlap-2026-10-12/post-build-captures/studio-home-panel-1280x820-final-r4/editing-studio-home-panel.png) concorde avec le code pour l’état vide et le panneau partagé ouvert. La capture à [1280 × 820, version et commentaire de fixture](../studio-de-montage-2026-10-11/post-build-captures-2026-10-12/studio-review-1280x820-final-r5/editing-studio.png) confirme les trois colonnes et la timeline de revue. Dans ces snapshots egui, la WebView2 enfant n’est pas capturée : le lecteur noir ne prouve ni ne réfute le décodage vidéo ou le son en fenêtre interactive.

Dans les références HyperFrames, le panneau de gauche change de contenu avec les onglets, l’aperçu central garde une zone dédiée et la timeline inférieure montre plusieurs pistes et clips. Le Studio actuel ne possède pas de catalogue de compositions/médias ni de modèle de clips/pistes. Le défaut est donc à la fois une hiérarchie visuelle faible et un écart de capacité, pas un simple problème de couleurs.

## Statut et limites

**Intégration visuelle — 13 octobre 2026 :** la disposition de la maquette est maintenant intégrée dans le Studio natif : onglets Compositions/Assets/Rendus, aperçu central, commentaires à droite et timeline pleine largeur avec pistes. La capture post-build à [1600 × 1000](../../../work/studio-editor-2026-10-13-09/editing-studio.png) montre le shell depuis un profil de diagnostic isolé et un rendu de démonstration synthétique.

La prise en charge des données et du montage reste limitée aux fonctions existantes. **Rendus** conserve la liste réelle, la sélection de version, les commentaires et les commandes de revue. La timeline montre ce rendu comme un seul segment en lecture seule et place les marqueurs de commentaires; elle ne charge pas des séquences, clips audio ou pistes éditables. **Compositions** et **Assets** affichent leurs états vides tant qu’aucun modèle de séquences ou de médias n’existe. Les commandes de coupe, d’aimantation, de liaison, d’ajout de piste, d’import et d’export restent désactivées.

La capture utilise une vidéo générée pour le diagnostic; ses barres de couleur ne sont pas un aperçu de contenu utilisateur. Les captures framebuffer qualifient la disposition native, pas la lecture audio ou vidéo interactive de la WebView2.

**Correction après audit du 12 octobre :** les premières maquettes affichaient « Voir l’image » comme si c’était une action déjà présente; le code permet actuellement d’ouvrir l’ancrage depuis le timecode ou la vignette, sans bouton libellé. Le bouton est maintenant décrit comme un raccourci proposé. Les images ont aussi été corrigées pour représenter les cases de sélection groupée, la preuve exacte, **Utiliser l’image courante**, l’annulation du brouillon et les actions de validation/réouverture conditionnelles. Le réglage de qualité **1080p** et le plein écran sont de nouvelles propositions du lecteur.

L’audit a aussi corrigé dans le code le texte d’état vide tronqué du panneau Commentaires. La vérification Cargo a découvert un import d’extension Wry manquant dans HyperFrames Studio; cet import a été ajouté pour rétablir la compilation du binaire. La prochaine étape d’édition multipiste nécessite toujours de choisir le sens d’une « composition », la persistance des séquences et clips, les règles d’édition/annulation et le moteur qui produit l’aperçu et le rendu final. La spécification garde ces décisions séparées du maquettage.
