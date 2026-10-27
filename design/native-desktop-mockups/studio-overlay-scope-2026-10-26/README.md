# Studio — voile pleine largeur pour Frames de conception — 26 octobre 2026

## Demande et portée

La demande utilisateur explicite est que l’overlay **Frames de conception** recouvre toute la largeur de l’écran. La capture jointe montre une planche étroite à gauche et le contenu Studio (aperçu et Commentaires) à sa droite; ce contenu doit être assombri par le voile. Le panneau de la planche reste à sa largeur actuelle, plafonnée à 620 points.

La portée est toute la surface propriétaire du Studio, y compris les colonnes d’aperçu et de Commentaires, sous le shell global et jusqu’au bord du contenu central. Le dock partagé à droite est une surface native séparée et reste hors du voile. Les consignes du dépôt guident le workflow; elles ne remplacent pas la demande produit explicite.

## Éléments examinés

- La capture utilisateur [avec la zone globale encadrée](baseline-global-chrome-user-capture.png) mesure 1930 × 1044 px. La capture [avec le dock Navigateur ouvert](baseline-browser-dock-user-capture.png) mesure 1919 × 1031 px. Le hash de la build capturée n’est pas fourni.
- `shell_ui.rs` dessine la barre de menus/fenêtre, la barre globale et les onglets. `editing_studio_ui.rs` rend le titre et les commandes propres au Studio; `editing_studio_editor_ui.rs` possède la planche et la bibliothèque du Studio.
- `render_editor_workspace` recevait le rectangle de sa seule colonne d’édition (environ 620 px dans la capture), et cette colonne servait aussi à borner le voile. Le rectangle `studio_content_rect` de l’écran parent couvre toute la surface centrale du Studio; il est maintenant transmis au voile pour assombrir également l’aperçu et Commentaires.
- Avant correction, `library_drawer` dessinait également son voile sur tout `ctx.content_rect()` et plaçait son tiroir depuis l’ancrage global. Il utilise maintenant `studio_rect` pour le voile, le placement et la hauteur du tiroir.
- Le voile du tiroir Navigateur est déjà limité à ses `bounds`; la boîte de reprise `/tools` est une vraie décision bloquante qui peut perdre des changements non persistés en mémoire.

## Maquettes pré-code

Les lignes turquoise indiquent où commence la portée du voile local dans la surface Studio. Les légendes ajoutées sous les captures sont des annotations de conception, pas des contrôles du logiciel. La bordure rouge reste celle dessinée par l’utilisateur sur la capture source.

![Voile de Frames limité sous le shell global](mockup-global-chrome-protected.png)

![Voile de Frames limité au Studio avec le dock Navigateur visible](mockup-browser-dock-protected.png)

Les fichiers SVG sources de ces compositions sont disponibles à côté des PNG.

## Décision de conception

1. Le panneau **Frames de conception** garde une largeur maximale de 620 points et ses contrôles actuels. Son voile couvre toute la largeur et la hauteur de la surface centrale du Studio. Le shell global, ses sélecteurs et commandes de fenêtre restent visibles et utilisables.
2. Le clic extérieur ferme le modal seulement dans sa portée locale et absorbe ce clic; il ne déclenche pas le contrôle situé dessous. Fermer, Échap, et les fermetures à la sélection d’une frame/version gardent leur comportement.
3. Une scrim sur toute la fenêtre est réservée à un dialogue explicitement bloquant : urgence de sécurité, confirmation d’une action destructive irréversible, perte de données non enregistrées réellement en jeu, ou erreur globale qui empêche de continuer. Le message doit expliquer le blocage et offrir une sortie sûre. Les erreurs/contextes locaux restent près de leur contenu.
4. Le dock droit/bas garde sa propre emprise; aucun voile Studio ne passe sous son HWND enfant. Si le dock est masqué, le voile va jusqu’au bord droit de la fenêtre de travail.

Cette séparation suit la distinction documentée entre dialogue modal bloquant et surface contextuelle : [Microsoft — Dialogs and flyouts](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/dialogs-and-flyouts/), [Apple — Modality](https://developer.apple.com/design/human-interface-guidelines/modality?language=_1), [Apple — Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets?changes=_1_1). Elle reprend aussi le modèle de panneaux de travail dockables de Photoshop, où les panneaux appartiennent au workspace ([Adobe Photoshop — Dock or undock panels](https://helpx.adobe.com/photoshop/desktop/get-started/learn-the-basics/dock-undock-panels.html)).

## État de preuve

Les captures fournies sont les seules captures visuelles de cet état. Elles montrent le shell, la planche, la colonne Studio et le dock; elles n’identifient pas le binaire. La comparaison source/capture confirme les propriétaires et les commandes visibles, mais ne prouve pas que le binaire ouvert exécute le commit de travail courant. Aucun état live supplémentaire de la fenêtre utilisateur n’était accessible pendant cette analyse. Les SVG ci-dessus sont des maquettes annotées basées sur ces captures, pas des captures post-build.
