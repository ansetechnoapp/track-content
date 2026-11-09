# Nettoyage visuel du Studio — 6 novembre 2026

## Demande et portée

La capture utilisateur [baseline](baseline-user-capture.png) encadre la rangée globale d’onglets et un petit emplacement à droite de l’Inspecteur. La vue locale sélectionnée dans cette capture est **Texte & audio**. Le Studio natif est l’écran visé; le bandeau de la fenêtre Windows et les onglets locaux du Studio restent en place.

Le deuxième encadré ne contient aucun contrôle lisible dans la capture fournie. Le code courant affiche toutefois **Partager cette sélection** dans l’en-tête de l’Inspecteur de **Montage vidéo** et de **Timeline**. J’interprète ce marqueur comme une demande de retirer ce raccourci de l’Inspecteur de **Montage vidéo**; le partage reste accessible dans l’en-tête de la composition. Cette correspondance est une inférence, car le partage n’est pas affiché dans l’Inspecteur de **Texte & audio**.

## Comparaison code et capture

- Le code de `shell_ui.rs::top_toolbar` affiche la rangée globale puis `workspace_tab_strip`; les onglets servent à sélectionner et fermer les espaces ouverts.
- La capture utilisateur montre **Studio de montage**, **Accueil agents** et **Navigateur** dans cette rangée. Le build et le facteur DPI de cette capture ne sont pas identifiés.
- La capture native synthétique `baseline-text-audio/editing-studio-text-audio.png` provient du build diagnostique courant `762fe7cf…`, exécutable SHA-256 `63278561…`, à 1920 × 1028 points. Elle confirme la rangée globale dans le code courant et montre **Texte & audio**. Sa fixture synthétique ouvre le panneau global **Projets**; elle ne représente pas la session réelle de l’utilisateur.
- `editing_studio_text_audio_ui.rs::inspector_panel` ne dessine pas de commande dans l’emplacement marqué. La capture `baseline-montage-video/editing-studio-montage-video.png`, avec une sélection vidéo synthétique, confirme que **Montage vidéo** présente le bouton **Partager cette sélection** dans l’en-tête de son Inspecteur.

## Proposition pré-code

Les propositions sont des compositions déterministes à partir des captures natives. La rangée globale est retirée dans le Studio; les pixels sous la barre de titre sont réajustés verticalement pour représenter l’espace libéré. Dans la variante **Montage vidéo**, le bouton de partage de l’Inspecteur est aussi masqué. Les libellés et autres commandes visibles proviennent du build diagnostique courant.

![Proposition Texte & audio sans rangée d’onglets globale](proposal/proposal-text-audio-1920x1028.png)

![Proposition Montage vidéo sans rangée globale ni bouton de partage dans l’Inspecteur](proposal/proposal-montage-video-1920x1028.png)

La transformation verticale de 3,2 % sert à représenter le reflow; ce n’est pas une capture du rendu après modification. Les PNG post-build dans `post-build/` seront la preuve du rendu réel de la source modifiée.

## Décision d’interface

Sur Windows, masquer `top_toolbar` seulement lorsque `Screen::EditingStudio` est actif. La barre de titre et ses menus restent présents. Les onglets ouverts et leur ordre ne changent pas; la rangée revient sur les autres écrans, où l’utilisateur peut sélectionner ou fermer ces onglets. Depuis le Studio, **Affichage → Accueil agents** et le bouton navigateur de la barre de titre gardent des accès aux autres espaces.

Dans **Montage vidéo** seulement, retirer **Partager cette sélection** de l’en-tête de l’Inspecteur. Le même partage reste dans l’en-tête de la composition; **Timeline** garde son bouton d’Inspecteur. Aucune donnée de projet, sélection ou préférence n’est modifiée.

## Critique et validation attendue

- La tâche principale — le montage — commence directement sous la barre de titre; le Studio gagne la hauteur de la rangée supprimée.
- Les onglets globaux ne sont plus visibles dans le Studio, donc leur sélection et fermeture directes ne sont plus disponibles depuis cet écran. Les routes existantes de la barre de titre restent présentes et la rangée réapparaît hors du Studio.
- Le raccourci de partage est retiré de l’Inspecteur de **Montage vidéo** et reste dans l’en-tête de la composition. Le partage sur **Timeline** n’est pas touché.
- La demande est vérifiée à 1920 × 1028 points dans les captures post-build **Texte & audio** et **Montage vidéo**, puis à 980 × 780 points dans l’état compact. Les captures diagnostiques synthétiques ne prouvent pas le DPI, les clics ou la fenêtre utilisateur réelle.

État : implémentation compilée et revue visuellement sur captures diagnostiques synthétiques.

## Résultat post-build

Sur Windows, `top_toolbar` est masqué uniquement quand `Screen::EditingStudio` est actif. La barre de titre native et les onglets locaux du Studio restent visibles; la rangée globale revient sur les autres écrans. Dans **Montage vidéo**, le bouton **Partager cette sélection** de l’Inspecteur est masqué. Il reste dans **Timeline**, et le partage de l’en-tête de composition reste disponible selon la disposition.

Les captures post-build proviennent du bundle diagnostique `f61d4983ddadf17120d3f90c31092f37c9e1d872f835bdf3edbfa090af4e810b` (SHA-256 exécutable `d800bf6729a84f84c5e75efd9904412e387b7a13ab97254802b79d4052ed4e74`) : [Texte & audio, 1920 × 1028](post-build/text-audio-1920x1028/editing-studio-text-audio.png), [Montage vidéo, 1920 × 1028](post-build/montage-video-1920x1028/editing-studio-montage-video.png), [Montage vidéo, 980 × 780](post-build/montage-video-980x780/editing-studio-montage-video.png), [Timeline avec bouton de partage, 1920 × 1028](post-build/timeline-1920x1028/editing-studio-timeline.png) et [Accueil avec onglets globaux, 1920 × 1028](post-build/home-1920x1028/home.png). La revue confirme l’absence de chevauchement compact et le retour des onglets hors du Studio.

Le petit encadré fourni est vide dans la capture **Texte & audio**, où aucun contrôle correspondant n’est dessiné. Son interprétation comme le bouton de partage de l’Inspecteur en **Montage vidéo** reste donc une inférence, vérifiée dans cette autre vue. Si l’encadré visait un autre détail, cette capture ne permet pas de l’identifier.

Le build diagnostique a réussi et le bundle a été publié dans `target/agent-updates/`; il n’a pas été activé et la fenêtre Desktop n’était pas ouverte. Les PNG utilisent des fixtures synthétiques : ils ne prouvent pas les clics, le DPI ou le rendu dans le projet réel. Aucun test automatisé n’a été exécuté. L’audit statique a confirmé la portée Windows/Studio et les routes de navigation conservées. L’export de `CompositionClipEffect` et `CompositionClipEffectKind` dans `editing_studio/mod.rs` a aussi été ajouté pour permettre au build du code déjà présent de résoudre ces types.
