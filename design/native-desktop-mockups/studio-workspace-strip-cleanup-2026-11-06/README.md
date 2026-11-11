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

## Suivi — demande confirmée du 11 novembre 2026

La demande du 11 novembre porte uniquement sur la rangée encadrée dans la nouvelle capture utilisateur : les onglets globaux **Studio de montage**, **Accueil agents**, **Navigateur** et **+**. Elle ne réitère pas le retrait du bouton de partage de l’Inspecteur. Le code courant n’avait pas la condition de masquage décrite plus haut et le live montrait toujours cette rangée; la décision du 8 novembre de la rétablir pour préserver une navigation visible est remplacée par cette demande plus récente.

**Comparaison code–capture avant correction :** `app/shell_ui.rs::top_toolbar` rendait `application-toolbar` sur `Screen::EditingStudio` et appelait `workspace_tab_strip`; la capture live actuelle montre les trois onglets et le bouton **+** dans cette rangée. La capture native a été prise depuis `target/debug/track-content-desktop.exe`, session `2fdd9138-ebf9-43fb-a88e-217c252d45b0`, à 1920 × 1028 points, sur **Studio de montage → Audio** avec la modale TTS ouverte. Son SHA-256 est `0496079e0aa132e5552a2046cb27941aab9ab889baddf3e59a28982951230cd4`; fichier : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\1d459dc54b6ca032e570c7f585254d2571e8a78e4a298c11915fd57f546c9286.png`. La capture utilisateur jointe montre **Montage vidéo**; son build n’est pas identifié. Les deux captures confirment la rangée ciblée, mais seule la capture live identifie le binaire et l’état au moment de la vérification.

**Maquette ciblée pré-code :** [l’en-tête Studio sans la rangée globale](proposal/proposal-user-capture-strip-removed-2026-11-11.png) est un recadrage déterministe de la capture utilisateur. La bande d’onglets et son annotation rouge ont été retirées; le menu Windows, le projet actif, les onglets locaux du Studio, l’aperçu, l’Inspecteur et la timeline restent inchangés dans la portion visible. Le recadrage 1923 × 650 px illustre la portée de la modification; il ne prétend pas simuler le reflow vertical complet du build.

**Décision actuelle :** masquer tout `application-toolbar` seulement sous Windows quand `Screen::EditingStudio` est actif. Garder la barre de titre et ses menus, notamment **Affichage**; son menu existant donne accès à **Accueil agents**, **Navigateur**, **Outils web**, **HyperFrames Studio** et aux autres destinations. Le sélecteur **+** de la barre de titre reste disponible. La rangée globale revient sur les autres écrans. Les onglets locaux du Studio, les données et les autres actions ne changent pas.

### Résultat post-build du 11 novembre 2026

La build diagnostique `Build-AgentUpdate.mjs --diagnostics` réussit. Bundle `62af67959b552f24b8bb42147a0f36ac6c4cd9c4e2f504c6c1581d3171ffa065`, exécutable SHA-256 `5cf8976149028e90d8515b50a10c22fbb2230057b103cf6b0739ef909b021418`; ce bundle a servi aux captures uniquement. Une seconde build standard réussit avec `diagnostics: false` : bundle `983ff245c1338faa013365b2abd125b31e57e22a6dd4693d886680c048f34124`, exécutable SHA-256 `d7a8dd6f21919aeb7e72318c3fd7ae4133650c52b88fb96f0271f67177f67ac4`. Le `latest.json` local référence maintenant le bundle standard. Il est publié dans `target/agent-updates/`, mais le raccourci Windows n’a pas été activé; le manifeste indique qu’un redémarrage est requis pour charger son code.

Captures diagnostiques issues de fixtures synthétiques, inspectées visuellement : [Montage vidéo 1920 × 1028](post-build-2026-11-11/montage-video-wide-1/editing-studio-montage-video.png), [Audio 1920 × 1028](post-build-2026-11-11/audio-wide-1/editing-studio-audio.png), [Montage vidéo 980 × 780](post-build-2026-11-11/montage-video-compact-1/editing-studio-montage-video.png), [Accueil agents 1920 × 1028](post-build-2026-11-11/home-wide-1/home.png). Les deux captures Studio confirment l’absence de la rangée globale et la présence des menus, de l’en-tête et des onglets locaux. La capture Accueil confirme que la rangée globale reste visible hors Studio. Toutes indiquent `fixtureRevisionUnchanged: true`; elles ne valident pas les clics.

En compact, le Studio replie ses onglets locaux sur plusieurs lignes. La durée de lecture de l’aperçu est tronquée à droite dans cette fixture; le changement ne touche pas la largeur des colonnes. La capture compacte de référence n’a pas pu être obtenue depuis le binaire debug courant, qui ne possède pas `gui-diagnostics`; ce dépassement n’est donc pas attribué à cette correction. La fenêtre utilisateur utilise toujours `target/debug/track-content-desktop.exe`. Le bundle standard est prêt, mais le raccourci n’a pas été redirigé pour éviter d’activer ses autres modifications locales non revues.

`git diff --check` passe. `rustfmt --check` signale des lignes déjà présentes plus bas dans `shell_ui.rs` (2163–2193), sans signaler l’ajout ciblé; elles n’ont pas été reformattées. La build signale également un `unused_mut` préexistant dans `script_ui.rs`. Aucun test automatisé n’a été exécuté. Le premier lancement d’une capture a échoué sur `EEXIST`, car le dossier final avait été créé à l’avance; la relance avec un chemin absent a réussi. Le snapshot compact de référence depuis le binaire ordinaire a échoué car il n’était pas compilé avec `gui-diagnostics`.
