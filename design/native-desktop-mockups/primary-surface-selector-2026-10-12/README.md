# Sélecteur d’espace principal — 12 octobre 2026

## Portée

Cette proposition concerne uniquement les quatre choix de destination du shell visible sur l’accueil agents : `Atelier natif`, `Outils web`, `Studio de montage` et `HyperFrames Studio`. Elle remplace leur affichage simultané par un sélecteur compact qui conserve le libellé de la destination active et ouvre la liste au clic.

La demande et la capture annotée de l’utilisateur constituent l’intention de conception. Les flèches rouges servent de repères; elles ne font pas partie de l’interface. La capture fournie ne contient pas d’identité de build vérifiable.

## Références visuelles

- [Accueil agents actuel — build `gui-diagnostics`, 1920 × 1058, Bibliothèque fermée](baseline/home-library-closed-1920x1058.png) : capture egui fraîche du checkout courant, état projet vide de diagnostic.
- [Bandeau de fenêtre Windows](baseline/user-window-titlebar.png) : recadrage de 22 px de la capture fournie; il sert uniquement à conserver le cadre natif dans la maquette.
- [État replié proposé v2 — Atelier natif actif](proposed-collapsed-v2.png).
- [État ouvert proposé v2 — largeur du menu alignée sur le contrôle réel](proposed-menu-open-v2.png).
- [Maquette initiale v1 avec menu trop large](proposed-menu-open.png), conservée comme exploration précédente.
- [Spécification pré-code et comparaison](implementation-spec.md).
- [Script de composition déterministe](render_mockups.ps1).

Le build de base est `native/track-content-desktop/target/debug/track-content-desktop.exe`, feature `gui-diagnostics`, SHA-256 `2f307138e38fa1e3dec8f7b7c7663e0ce1ac2be0e9bf8b25d7b3682d898358a9`. La capture de diagnostic utilise un profil temporaire isolé, sans projet actif, sans plan ni décision agent. Le rapport automatique 1280 × 820 se trouve dans [snapshots.json](baseline/snapshots.json); la capture 1920 × 1058 à Bibliothèque fermée utilise le même binaire et le même profil après réglage de la seule préférence de visibilité de la Bibliothèque.

## Proposition

Le sélecteur garde une largeur stable suffisante pour `HyperFrames Studio`, affiche le nom courant avec un chevron et ouvre une liste descendante. L’option courante reçoit le même accent vert que l’état sélectionné actuel. Les libellés, infobulles, destinations et actions restent ceux du shell existant. Aucun raccourci, écran, donnée ou état métier n’est ajouté. Aucun mouvement personnalisé n’est proposé; l’ouverture et la fermeture suivent le contrôle egui.

Les deux images de proposition ont été comparées à la capture actuelle et au code avant l’implémentation. Le changement visuel intentionnel est limité au regroupement des quatre libellés dans le sélecteur. Le reste du shell, les onglets, les icônes, la Bibliothèque fermée et l’accueil projetless restent ceux de la capture de base. Le bandeau Windows provient de la capture utilisateur; le contenu de la fenêtre provient du build courant.

## Revue post-implémentation

À l’implémentation initiale, `Screen::Sites` affichait `Sites et médias` dans le sélecteur. Cette décision a ensuite été remplacée par la demande du 12 octobre ci-dessous : Sites est une destination du rail et le sélecteur affiche `Atelier natif` lorsque Sites est actif. Le texte fermé suit `Screen::Tools`, `Screen::EditingStudio` et `Screen::HyperframesStudio`; les autres écrans natifs indiquent aussi `Atelier natif`. Les quatre choix gardent leur ordre, leurs infobulles et leurs commandes existantes. Le style sélectionné conserve l’accent vert. À 1920 points, un espacement adaptatif garde le sélecteur à la place du groupe initial; il se contracte progressivement à la largeur minimale de 980.

Captures natives de l’implémentation initiale (`gui-diagnostics`, SHA-256 `fc2bbb8c7682885be115708f5cd73239e55a1a13c5c4f46c1847cca082382e48`) :

- [Sélecteur fermé — 1920 × 1058](post-build/home-selector-current-1920x1058.png), [1280 × 820](post-build/home-selector-current-1280x820.png) et [980 × 680](post-build/home-selector-current-980x680.png).
- [Menu réellement ouvert — 980 × 680](post-build/menu-open-980x680/primary-section-open.png) : les quatre options tiennent dans le menu et l’espace courant reste sélectionné.
- [Menu réellement ouvert — 1920 × 1058](post-build/menu-open-1920x1058-v2/primary-section-open.png). Cette capture diagnostique conserve la Bibliothèque ouverte alors que la préférence temporaire est fermée; elle prouve le rendu du menu, pas la fidélité de cette zone latérale. Le contenu de référence de l’état fermé reste la capture 1920 × 1058 ci-dessus.
- [Manifeste de la capture ouverte à 980](post-build/menu-open-980x680/snapshots.json) : la révision de la fixture n’a pas changé et aucun plan ni décision n’a été créé.

À 980 × 680, le sélecteur et les icônes de droite restent séparés. Le libellé de l’onglet actif est tronqué dans cette largeur; ce comportement existait avant cette modification. La capture initiale du menu avec la Bibliothèque ouverte, les essais de style et les placements rejetés sont conservés dans `post-build/` comme historique. La maquette v2 corrige la largeur du menu de 244 à 158 points d’après le rendu natif.

`rustfmt --edition 2024 --check` passe sur les fichiers Rust touchés, `node --check` passe pour le captureur, et le build Cargo ciblé réussit sans avertissement. Aucun test n’a été lancé. Le rendu fermé a été contrôlé aux trois largeurs indiquées; le menu ouvert a été contrôlé à 980 et 1920. Les captures diagnostiques n’exercent pas les clics de navigation : les commandes et infobulles ont été vérifiées dans le diff du shell.

## Audit et correction

L’audit initial avait fait afficher `Sites et médias` dans le sélecteur, mais ce choix a été remplacé le 12 octobre par la décision utilisateur de placer Sites dans le rail. La capture associée à cet audit reste un artefact historique et ne décrit plus le comportement attendu. La capture du menu ouvert à 980 × 680 confirme que les quatre options du sélecteur sont conservées.

Pour l’historique seulement, le binaire diagnostique de l’audit initial avait pour SHA-256 `b9a7b6efed785ffd4b5c403c7ac30e5f1dd57f53ad8f66679cec699ef460f5f7`; il correspond au mapping temporaire de Sites vers `Sites et médias`, désormais remplacé. Les validations de ce passage ne qualifient pas la modification du rail du 13 octobre, revue dans [sa propre capture post-build](../remove-tools-rail-shortcut-2026-10-13/README.md).

### Correction de placement demandée par l’utilisateur — 12 octobre 2026

Après comparaison avec la capture actuelle fournie par l’utilisateur, celui-ci précise que **Sites et médias doit être dans le rail gauche, sous Paramètres, et absent du sélecteur supérieur**. Cette décision remplace le choix visuel de l’audit précédent qui avait remis son libellé dans le sélecteur. Le nouveau comportement est consigné dans [la maquette de l’entrée Sites](../sites-rail-entry-2026-10-12/README.md). Quand l’écran Sites est actif, le sélecteur des quatre espaces principaux affiche `Atelier natif` pour permettre le retour vers le dernier écran natif.
