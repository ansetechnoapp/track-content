# Spécification — filtre des catégories Skills

Date : 11 novembre 2026  
Page : Studio de montage → Montage vidéo → Skills  
État principal : toutes les catégories, aucune sélection de clip  
État secondaire : liste du filtre ouverte  
État filtré : **Rythme & Découpage (1)**  
Maquette : viewport local 515 × 532, calé sur la capture utilisateur; PNG rendu en 2× depuis un viewBox 515 × 532. Le DPI et les points logiques de la capture source ne sont pas identifiés.

## Évidence de départ

- Capture utilisateur : `capture-utilisateur.png`, 515 × 532 px, build inconnu.
- Capture diagnostique actuelle : `baseline-current-build-skills-confirmed/editing-studio-montage-video.png`, 1920 × 1028 points; bundle `a845e4d057524e4a3d439adea12e95fb33b11b437679242fb0672f29d5626a6f`, empreinte exécutable `d46f5e95d57850ef31b2ee01a3711f2ff585e6a46fc3a608d487104eb4cf38ad`.
- La capture diagnostique confirme les onglets locaux, le titre **SKILLS MONTAGE VIDÉO · 7**, **Ajouter**, **4 colonnes**, l’aide, la cible, les sept filtres avec leurs comptes, les sept cartes et leurs deux commandes. Sa fixture affiche un clip texte ciblé; le rendu proposé garde la cible sans sélection comme dans la capture utilisateur.
- Source comportementale : `native/track-content-desktop/src/app/editing_studio_skills_ui.rs`, fonction `video_montage_skills_panel_contents`; source des cartes : renderer commun de cartes Skills. Le thème propriétaire est `editing_studio_theme.rs` : accent cyan existant, `TEXT_MUTED` gris et `PANEL_RAISED` gris sombre.

## Disposition proposée

1. Garder le titre, l’aide, la cible, les cartes et leurs commandes à leur place.
2. Remplacer la rangée de filtres qui s’enroule sur plusieurs lignes par un seul `ComboBox` compact, à gauche sous la cible. Texte fermé : **Catégorie · Toutes (7)**. Le libellé et le contrôle tiennent sur une ligne à la largeur de la capture.
3. Le menu présente dans l’ordre courant **Toutes (7)**, puis **Rythme & Découpage (1)**, **B-Roll & Couverture (1)**, **Cadrage & Dynamique (1)**, **Composition & Multi-plans (1)**, **Vitesse & Temporalité (1)**, **Transitions & Continuité (1)** et **🌐 Sites (1)**.
4. Le texte fermé devient **Catégorie · [nom] ([résultats])** après un filtrage. La sélection filtre le catalogue existant; choisir **Toutes (7)** revient à la liste entière. Recliquer la catégorie active la désélectionne, conformément au comportement actuel.
5. Dans les seules cartes **Montage vidéo**, afficher la catégorie en petit texte `TEXT_MUTED`, sans `PANEL_RAISED` ni accent cyan. Les titres restent en `TEXT`; les cartes **Texte & motion design** et **Audio & voix** gardent leur style actuel.

## Comportement et accès

- Conserver le tri, les libellés, les comptes calculés, la sélection locale de catégorie et les actions de carte.
- Le ComboBox garde l’accès clavier fourni par egui; flèches et validation sélectionnent une option, Échap ferme la liste et le contrôle conserve le focus. Vérifier ces détails sur la fenêtre après build.
- Les catégories complètes restent disponibles dans le menu; les libellés de cartes peuvent être tronqués à leur largeur actuelle.
- Aucun mouvement n’est nécessaire. L’ouverture et la fermeture restent immédiates.

## Critères d’acceptation

- À 515 px de largeur, le filtre fermé occupe une seule ligne et les quatre colonnes restent en place.
- Les huit choix affichent leurs comptes et sont atteignables au clavier et au pointeur.
- Choisir une catégorie laisse les cartes correspondantes; **Toutes (7)** restaure les sept cartes.
- La catégorie reste lisible sur chaque carte sans fond cyan; le titre de technique domine.
- Une sélection de filtre active montre le nom complet dans le contrôle, sans déborder de la largeur disponible.
- Les autres catalogues Skills conservent leurs badges.

## Évaluation

La maquette conserve la hiérarchie réelle du panneau et réduit le bloc de filtres de trois lignes à une. Elle garde la fonction de chaque élément distincte : le contrôle sélectionne, la ligne grise associe une technique à sa catégorie. Le menu masque les choix tant qu’il n’est pas ouvert; son intitulé permanent expose clairement sa fonction. Les images sont des propositions, pas une preuve de comportement natif.

## Revue après implémentation

Le bundle diagnostique `4d3b8b50c5473e6a067a361a1876ada4e700247429db82dfa8dda0f26c7378ee` compile avec succès. Les captures post-build [large](./post-build-skills-wide/editing-studio-montage-video.png) (1920 × 1028) et [compacte](./post-build-skills-compact-confirmed/editing-studio-montage-video.png) (980 × 680) confirment le filtre fermé sur une ligne et les métadonnées discrètes. En compact, les cartes commencent plus haut qu’avant le changement.

Le bundle n’a pas été activé dans la fenêtre utilisateur. Les interactions réelles du ComboBox — ouverture, choix, réinitialisation, pointeur et clavier — restent à vérifier; l’état ouvert et l’état filtré ne sont montrés que par les maquettes. Aucun test automatisé n’a été exécuté pour cette demande.
