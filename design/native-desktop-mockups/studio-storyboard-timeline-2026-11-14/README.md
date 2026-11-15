# Timeline de conception dans Frame sélectionnée — 14 novembre 2026

> **Décision remplacée le 15 novembre 2026 :** le cloisonnement du storyboard et de la composition décrit dans cette fiche n’est plus la règle produit. La Composition est l’unique autorité temporelle; `DesignFrame` est liée à un `ImageClip` et sa durée est un miroir. Les détails ci-dessous documentent le prototype et la décision historique. La règle active, les pistes, l’automatisation et les critères de recette sont dans la [spécification de la timeline unifiée](file:///C:/Users/kevin/.gemini/antigravity/brain/d39871a0-6056-44fa-b743-b732966da0a3/cahier-des-charges-timeline-synchronisee.md) et la [référence UI/UX active](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md#timeline-unifiée-composition-ssot-15-novembre-2026).

## Statut

Maquette et spécification préparées, puis implémentation intégrée au Studio natif. L’audit a corrigé le « Ajuster » incomplet, le débordement vertical, la sélection refusée qui désynchronisait le playhead, et l’idempotence de la migration v13. Le rapport de preuve consigne les validations et les trois échecs non liés au storyboard; la fenêtre Desktop n’était pas ouverte pour une capture live.

Le [plan d’implémentation détaillé](implementation-plan.md) consigne les lots, les contrats de données, les décisions appliquées et les validations restantes.

Le [cas de recette réel — Pompéi](real-case-test-pompei.md) s’appuie sur une planche de production de douze frames et consigne l’état réellement observé dans Desktop.

### Implémentation raccordée

- `DesignFrame.duration_us` est stocké en microsecondes; la migration v13 initialise les anciennes frames à `NULL`.
- La projection place les frames dont la durée forme un préfixe continu. Après un manque, elle conserve les durées connues dans « À caler » sans fabriquer de timecode.
- Dans **Frame sélectionnée**, la timeline permet le zoom par boutons ou `Ctrl` + molette autour du pointeur, le scrub, la sélection, le réglage numérique, le rognage de fin, ainsi qu’Annuler/Rétablir (historique local, distinct de la composition). Un changement est enregistré une fois à la validation ou au relâchement.
- Les modifications de durée ne changent ni la révision ni l’approbation visuelles. Le scrub prévisualise l’image, puis synchronise la sélection, les commentaires et la carte de la planche au relâchement. Un clic sur une frame minutée dans la planche place aussi le playhead à son début; une frame « À caler » conserve le dernier temps connu.
- « Ajuster » calibre la durée connue sur la largeur visible; les rangées et l’en-tête se contractent dans la hauteur minimale. Le badge de timecode reste dans la règle, y compris près des bords.
- Une sélection refusée par le workspace ne change ni le playhead, ni la révélation de carte, ni la vue; un scrub refusé restaure le playhead d’origine.
- `cargo fmt` et le `cargo check` final passent. La suite native finale compte 996 tests passés, 6 échecs hors storyboard et 4 ignorés; les tests de timeline et de migration passent. Détails et limites dans le [rapport d’audit](audit-2026-11-14.md).

## But et parcours

Depuis Studio de montage → Frame sélectionnée, l’utilisateur doit voir la progression temporelle des scènes et de leurs frames sans quitter l’aperçu, la planche ou les commentaires. Il choisit une frame, cale sa durée, puis repère son début et sa fin sur une règle de temps.

La timeline du bas est une **timeline de storyboard**. Elle représente les images de conception avec leurs durées; elle ne prétend pas être une piste de la composition vidéo.

## Baseline observée et comparaison code/capture

La capture [Frame sélectionnée — fenêtre Desktop live](baseline/frame-selected-live-1280x820.png) a été prise le 14 novembre 2026 par la commande Desktop snapshot, sans clic ni navigation.

- Écran : Studio de montage → Frame sélectionnée; main_view=frame, planche intégrée, modal fermé.
- Viewport : 1280 × 820 points, pixels_per_point=1.
- Fenêtre : processus 51192, target/debug/track-content-desktop.exe, démarré le 14 novembre à 15:30:53, SHA-256 901DF90591DBA15EB1C33192F42EBFB10A15899041602432C74B893098E9026A.
- Snapshot : SHA-256 db30ccec2c279fbbe395b8f38e5f60c6fa0f9141429aa022e9bbc578266f68d9.
- État métier rendu : aucune révision de planche sélectionnée; l’aperçu et la planche affichent leur état vide. Le panneau Commentaires montre une erreur indiquant que l’identifiant de projet consulté n’existe pas dans le registre canonique actif. Le code affiche les erreurs de workspace.design et utilise l’état vide quand aucune révision n’est sélectionnée; le rendu correspond à ces branches. La maquette n’utilise aucune donnée de ce projet.

Correspondance des éléments visibles :

- La barre de titre et les menus Windows précèdent l’interface Studio. Le nom de projet, le bouton désactivé « Exporter la timeline » et les destinations du Studio correspondent à l’état de la fenêtre.
- « Frame sélectionnée » est l’onglet actif parmi Montage vidéo, Lecteur vidéo, Timeline, Texte, Audio et Visuels du script. Les libellés sont définis dans editing_studio_editor_ui.rs::render_view_navigation.
- À gauche, frame_panel_ui rend « FRAME DE CONCEPTION », « Actualiser » et, en l’absence de révision, « Aucune image de conception » avec son aide.
- Au centre, board_inline_ui rend les deux sources « Planche de conception (12 frames) » et « Captures vidéo du projet », le titre « Frames de conception », « Agrandir » et l’état vide. Les cartes présentes dans la maquette sont fictives.
- À droite, comments_panel_ui rend « Commentaires », « FACULTATIF », Corriger / Refaire / Remarque, le conseil facultatif, le ciblage Texte / Point / Zone, le champ et l’état de sauvegarde. La capture live montre en plus l’erreur du projet; la maquette de démonstration ne la masque pas, elle utilise une autre donnée synthétique valide.
- La règle, le playhead et les clips déjà existants sont dessinés par editing_studio_composition_ui.rs::paint_timeline_ruler et paint_timeline, dans l’éditeur multipiste. Ils ne sont pas raccordés à Frame sélectionnée.

Propriétaires de l’écran et références : [editing_studio_editor_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_editor_ui.rs), [editing_studio_design_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_design_ui.rs), [editing_studio_composition_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs) et [editing_studio_theme.rs](../../../native/track-content-desktop/src/app/editing_studio_theme.rs).

## Maquettes

Les images sont déterministes et toutes les scènes, remarques, durées et timecodes qu’elles montrent sont synthétiques. L’illustration de la forêt et de la cabane est dessinée en SVG; elle n’est pas un média de production.

- [Vue large — 1280 × 820](mockup/storyboard-timeline-wide-1280x820.png) : F04 est sélectionnée, le playhead est à 00:02.150 et les 12 durées totalisent 8,00 s.
- [Fenêtre compacte — 980 × 780](mockup/storyboard-timeline-compact-980x780.png) : la navigation locale passe sur deux rangées; la planche utilise son mode existant à une colonne.
- [État partiellement calé — détail 1280 × 280](mockup/storyboard-timeline-partially-timed-1280x280.png) : les six premières frames occupent 3,85 s; F07–F12 restent dans une file « À caler », sans timecode inventé. F07 est sélectionnée; le playhead reste absent parce que son départ est inconnu.
- [Source SVG et script de rendu](mockup/render-mockups.mjs) : régénère les trois PNG avec ImageMagick, sans dépendance ajoutée.

## Décision de modèle proposée

L’analyse jointe recommande une combinaison de durée narrative et de composition. Le code vérifié ne permet pas encore de faire cette liaison :

- DesignFrame contient son identifiant, son ordre et ses révisions; DesignScene contient son ordre et son titre. La règle de production exige 12 images distinctes par scène, mais aucun temps.
- Composition::script_timeline_projection() expose des intervalles de texte et de narration, mais ne porte pas de frame_id et n’attribue pas un segment de Script à une image.
- ImageClip porte déjà un début et une durée dans la composition, mais aucune référence à DesignFrame. Un chemin d’image commun ne désigne pas nécessairement une occurrence unique dans le montage.

La solution livrée utilise **des durées explicites appartenant au storyboard** comme première source de vérité :

1. `duration_us: Option<i64>` appartient à `DesignFrame` et à `studio_design_frames`. `None` signifie « à caler »; la création d’une planche n’invente pas de durée.
2. Calculer start_us par cumul des durées, dans l’ordre scène puis frame. Le début n’est pas persisté séparément.
3. Dès la première durée manquante, la frame concernée et les suivantes restent dans « À caler » : leur départ ne peut pas être calculé tant que le trou n’est pas réglé.
4. Conserver cette donnée dans le stockage de conception, pas dans le JSON de composition. La migration SQLite 12→13 ajoute la colonne nullable; les lignes existantes restent à `NULL`.
5. Garder l’alignement sur Script/voix et la liaison vers un ImageClip comme phases séparées, après définition d’une association explicite et révisable.

Cette décision évite que des durées estimées depuis la narration ou des occurrences d’images soient présentées comme des repères confirmés. Elle laisse ouverte la future option d’afficher un alignement suggéré par le Script après qu’un lien explicite existe.

## Contrat de l’interface livrée

### Hiérarchie et géométrie

- Préserver le shell, l’aperçu à gauche, la planche intégrée au centre-gauche et Commentaires à droite.
- Ajouter sous ces panneaux une timeline de conception sur toute la largeur de travail du Studio, donc sous les commentaires également.
- La vue large utilise une hauteur initiale de 220 points. Le séparateur horizontal pleine largeur règle cette hauteur entre 168 et 320 points. Le réglage reste temporaire à la session.
- La timeline reste ancrée en bas. En faible hauteur, seul le contenu supérieur défile verticalement; la vue conserve au moins 160 points pour ce contenu lorsque l’espace le permet.
- À 980 × 780, les trois panneaux restent visibles et la planche utilise son mode existant à une colonne. Sous le seuil actuel des colonnes, le repli empilé existant demeure.
- Le séparateur répond directement au pointeur. Son nom accessible proposé est « Redimensionner la hauteur de la timeline de conception »; le focus et le réglage clavier doivent suivre le contrôle partagé de redimensionnement.

Les proportions des panneaux dans les maquettes sont illustratives. Les textes de l’application existante sont conservés; les annotations « EXEMPLE SYNTHÉTIQUE » ne font pas partie du produit.

### Règle, rangées et durées

- En-tête : « Timeline de conception », durée connue, compte de frames définies/à caler, Annuler / Rétablir local et zoom − / Ajuster / +.
- Règle : timecode 00:00.000, graduations déterminées par le zoom.
- Rangée « SCÈNES » : un bloc parent par scène, de son premier début connu à sa dernière frame minutée.
- Rangée « FRAMES » : un bloc par frame, dans son ordre de planche; sa largeur traduit duration_us. Le bloc sélectionné reprend l’accent du thème et montre des poignées de rognage à son bord droit.
- Les frames après la première durée absente apparaissent dans une rangée « À CALER », ordonnée mais hors échelle. Elles ne reçoivent ni position, ni durée, ni playhead fictifs.
- La valeur est ajustable par glissement du bord droit; une commande « Définir la durée… » ouvre aussi une saisie numérique sur la frame active. La granularité proposée est 10 ms, affichée au centième dans le champ et au millième dans le timecode. Le stockage reste en microsecondes.
- « Ajuster » montre toute l’étendue connue; `Ctrl` + molette garde le temps sous le pointeur. Les boutons − / + restent une voie d’accès clavier et pointeur.

### Sélection, scrubbing et commentaires

- Clic sur une frame de la planche ou un bloc minuté : sélectionner sa révision, déplacer le playhead à son début, afficher l’image à gauche et cibler ses remarques à droite.
- Glisser le playhead dans une plage connue : sélectionner la frame qui contient ce temps; révéler sa carte dans la planche.
- Clic sur une frame de « À caler » : afficher sa frame et ses remarques, mais conserver le playhead à sa dernière position connue sans prétendre que la frame a un timecode.
- Le glissement du bord droit change la durée de la frame; les temps suivants se recalculent par cumul. Il n’y a ni déplacement libre de frame ni piste audio/vidéo dans cette première proposition.
- Le panneau Commentaires garde les comportements actuels et suit la frame active. La validation de la planche, le statut des révisions et l’ancrage Texte / Point / Zone restent distincts de la durée.

Le scrubbing sélectionne des images fixes; il ne lit pas une vidéo ni une animation. Aucun bouton Lecture n’est proposé.

## Tokens visuels

Reprendre les constantes du thème natif observé, sans introduire une nouvelle palette : APP_BG #141414, PANEL #262626, CANVAS #292929, SEPARATOR #404040, ACCENT #00C1CD, TEXT #E0E5E5, TEXT_MUTED #9C9C9C, PLAYHEAD #939393 et poignée blanche. Les tailles 10/11/13/15 points existantes servent de repère pour les petits libellés, le corps et les titres. Les SVG respectent cette hiérarchie de façon approximative; aucun contraste n’a été mesuré et la maquette ne prouve ni le focus clavier ni l’arbre d’accessibilité.

## Contenus exclus et questions ouvertes

- **Auto-alignement sur le Script ou la voix :** pas de lien frame → segment établi; ne pas calculer ni afficher cette durée comme une vérité. Une future suggestion de calage doit montrer sa source et être acceptée explicitement.
- **Pistes audio ou forme d’onde :** hors périmètre de cette proposition. Elles demanderaient une association déterministe entre scènes, frames et segments.
- **Conversion de la planche en montage :** hors périmètre; une liaison explicite frame → occurrence ImageClip est nécessaire avant de modifier une composition.
- **Captures vidéo du projet :** leurs captures ont déjà des timecodes. Leur timeline doit rester un mode distinct, conçu avec le modèle de capture, et n’est pas représentée dans ces maquettes.
- **Décisions numériques appliquées :** ancienne durée `None`, minimum 10 ms, pas de saisie 10 ms, maximum six heures par durée et pour la somme du storyboard; le rognage se borne avant la validation.
- La largeur très étroite où les colonnes du code existant s’empilent n’est pas illustrée; la maquette compacte couvre 980 × 780 uniquement. Ne pas généraliser cette preuve à d’autres DPI ou tailles.

## Revue visuelle et validation effectuée

La capture baseline a été comparée aux propriétaires Rust listés plus haut avant la maquette. Les trois PNG ont été régénérés depuis le SVG déterministe et inspectés à leur résolution native. La maquette complète représente les commandes livrées, dont « Définir la durée… », Annuler et Rétablir; l’état illustré rend Rétablir indisponible. Les données de scène, les textes, l’illustration et les timings sont synthétiques.

`cargo fmt --check` et `cargo check --manifest-path native/track-content-desktop/Cargo.toml` passent; le build garde l’avertissement préexistant sur `append_session_log`. Aucun test automatisé n’a été ajouté ou lancé, conformément à la consigne de tâche. La capture native post-build et le contrôle interactif dans la fenêtre restent à faire; cette limite ne qualifie pas le rendu de runtime.
