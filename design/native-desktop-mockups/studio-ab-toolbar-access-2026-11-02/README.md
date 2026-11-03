# Accès à Assembler A/B dans la barre de timeline

**Date : 2 novembre 2026**  
**Périmètre : Studio natif → Montage vidéo**  
**Statut : build compilé; état au repos vérifié après build à 1920 × 1080 et 980 × 780 px.**

## Décision

Dans **Montage vidéo**, garder **Assembler A/B** visible à droite de la barre d’outils de timeline, juste avant **Sélection de passages**. La commande reste au même endroit dans les deux états. Au repos, ne pas afficher de rangée A/B sous la barre. Au clic, afficher à cet emplacement le panneau de sélection déjà implémenté; un nouveau clic sur le bouton actif ou **Annuler** ferme le mode.

La vue **Timeline** séparée ne reçoit pas cette commande. Le changement porte sur l’accès et la visibilité de la rangée. Les règles de sélection A puis B, l’éligibilité vidéo, les blocs de trois secondes et la création annulable restent ceux documentés dans [le brief A/B](../studio-ab-montage-video-replacement-2026-11-02/README.md).

## Comparaison avant code

La capture utilisateur annotée montre le bouton d’accès en permanence sous la barre. La capture native [post-build du build précédent](../studio-ab-montage-video-replacement-2026-11-02/postbuild-native-2026-11-02/editing-studio-montage-video.png) confirme cet ancien emplacement sur une fixture diagnostique synthétique à **1920 × 1080 px**. Avant le présent changement, `editing_studio_ab_ui.rs::draw_timeline_controls` dessinait le bouton et l’aide au repos, puis le panneau A/B en mode actif; `editing_studio_rush_ui.rs::toolbar` se terminait par **Sélection de passages**. Cette comparaison motive le déplacement décrit ci-dessous.

## Maquettes

- [État au repos](mockup/entry-state.png) : la commande est dans la barre, le bandeau inférieur est retiré et la règle remonte.
- [Mode A/B actif](mockup/active-state.png) : le même accès reste visible; le panneau affiche les emplacements A/B et les actions existantes.

Les maquettes déterministes réutilisent la capture native actuelle. Les médias, noms et pistes sont ceux de la fixture diagnostique; les panneaux A/B sont composés à partir des libellés et états du code. La preuve post-build ci-dessous confirme l’état au repos, y compris en fenêtre compacte. La maquette du mode actif reste une composition; le clic natif, le focus clavier et l’ouverture réelle du panneau n’ont pas été capturés.

### Contrat visuel et comportemental

- Conserver le libellé visible **Assembler A/B** et sa cible cliquable dans la barre de timeline de **Montage vidéo**.
- Le placer après les commandes de zoom et immédiatement avant **Sélection de passages**.
- Au repos, ne rendre aucun panneau, texte d’aide ou bouton A/B dans la rangée entre barre et règle.
- Au clic, afficher le panneau A/B à cette place; les sélections, messages, état désactivé de **Créer l’alternance**, et **Annuler** restent lisibles.
- Garder l’accès A/B visible pendant le mode actif. Un nouveau clic le quitte; le bouton **Annuler** du panneau reste disponible près des choix.
- Si **Sélection de passages** est actif, l’entrée A/B est désactivée et explique comment libérer la sélection.

## Rendu déterministe

Le script `render-mockup.mjs` produit les deux états depuis la capture du build courant :

~~~powershell
node design/native-desktop-mockups/studio-ab-toolbar-access-2026-11-02/render-mockup.mjs
~~~

## État au repos après build natif

Le véritable exécutable Desktop compilé avec `gui-diagnostics` a été lancé sur une fixture synthétique isolée. Les captures confirment **Assembler A/B** dans la barre, juste avant **Sélection de passages**, et l’absence de la rangée dédiée tant que le mode est fermé.

- [Capture 1920 × 1080](postbuild/entry-state-1920x1080.png) — SHA-256 : `BDE16CD1B5A18249A844FB7995B27FAB4D091E114BCF32295A9FFC949BA9D819`.
- [Capture compacte 980 × 780](postbuild/entry-state-980x780.png) — SHA-256 : `B105FA21F258752489E1B8B75426BD8986BB4928511E4078E95C71269EB98884`. Le bouton et son libellé restent visibles à cette largeur.

La fixture utilise un projet et des médias de diagnostic, pas un projet utilisateur. Le framebuffer egui ne comprend pas les pixels du lecteur enfant WebView2/CEF; son aperçu noir dans ces PNG ne représente pas le contenu du lecteur. Aucun clic sur **Assembler A/B**, interaction clavier ni état actif post-build n’a été enregistré.

