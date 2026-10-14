# Sélecteur d’espace principal dans Outils web — 14 octobre 2026

## Demande et portée

La capture fournie montre trois boutons de destination — `HyperFrames Studio`, `Studio de montage` et `Atelier natif` — dans la barre supérieure de l’écran Outils web. La demande porte sur leur remplacement par le même sélecteur d’espace que sur les autres écrans et son alignement au bord droit.

La capture mesure 1919 × 1025 px. L’identité du build n’est pas indiquée. Elle montre aussi `Terminal` et les icônes du panneau partagé. Le code présent dans le dépôt avait déjà masqué ces commandes dans `Screen::Tools` (voir [Outils web — panneau partagé masqué](../tools-web-panel-hidden-2026-10-14/README.md)); cet écart préexistant est hors de la demande actuelle. Le helper Desktop n’avait aucune session native ouverte pendant la comparaison.

## État initial : comparaison code–capture

- Avant cette correction, `tools_mode_bar` déclarait les trois boutons de destination pointés dans la capture. Leurs textes, dimensions et infobulles correspondaient à ceux de la capture. Ils ont depuis été remplacés par le sélecteur commun.
- `tools_mode_bar` conserve `Démarrer ou vérifier /tools`, `Téléchargements`, `Contexte actif` et les boutons Précédent, Suivant et Recharger. Les commandes d’ancrage et `Terminal` visibles dans la capture utilisateur étaient déjà absents du code initial.
- Avant cette correction, `menu_bar` affichait le sélecteur de destination à droite, avec `Atelier natif`, `Outils web`, `Studio de montage`, `HyperFrames Studio` et `Navigateur`. La correction a extrait ce rendu dans `primary_section_selector` pour le réutiliser dans `tools_mode_bar` et conserver ce placement au bord droit.
- Le contenu `/tools` et le panneau `Navigateur` visibles dans la capture ne sont pas concernés.

## Maquette pré-code

- [Comparaison de la capture utilisateur et de la proposition de placement](before-after.png)
- [Étude de placement du sélecteur sur la capture utilisateur](mockup-proposed.png)
- [Capture originale fournie par l’utilisateur](baseline-user-capture.png)
- [Capture native post-build](post-build-1919x1000/tools.png)
- [Comparaison de la capture utilisateur et du build courant](comparison-post-build.png)
- [Script de composition déterministe](render_mockup.py)

L’étude de placement reprend le bandeau fourni, affiche `Outils web` comme choix actif et place le sélecteur commun tout à droite. Le groupe d’actions se décale à gauche; les trois destinations ne sont plus des boutons séparés. Elle garde les contrôles visibles dans la capture d’origine uniquement pour isoler le changement demandé; ce n’est pas une représentation fidèle du code courant, qui a déjà masqué `Terminal` et les icônes d’ancrage.

Le sélecteur commun conserve ses cinq destinations et leurs transitions existantes; `Navigateur` est accessible depuis Outils web. Précédent, Suivant et Recharger gardent leurs actions. La comparaison post-build présente l’état réel compilé de la barre et sépare l’écart de version déjà présent dans la capture utilisateur.

## Revue après implémentation

`Build-AgentUpdate.mjs --diagnostics` a compilé le sélecteur et son placement avec le scheduler partagé. La capture `tools.png` a été produite par `--gui-snapshot tools` sur un profil `%TEMP%` isolé; elle confirme `Outils web` à droite, après le groupe d’actions, et les cinq destinations sont gérées par le même contrôle que sur les autres écrans. Elle montre aussi l’état existant sans `Terminal` ni icônes d’ancrage. Ce n’est pas une capture d’une fenêtre utilisateur interactive.

La revue source confirme que la sélection de `Atelier natif`, des deux Studios ou de `Navigateur` conserve les transitions déjà utilisées par les anciens boutons ou le sélecteur principal. Après la capture, le texte d’infobulle de l’option `Outils web` a été rétabli exactement comme sur le sélecteur partagé. La reconstruction n’a pas pu être relancée : la mémoire libre est descendue à 8 154 Mio, sous les 11 264 Mio requis par le bail Cargo (8 192 Mio de réserve système plus 3 072 Mio pour le build). Cette dernière différence est limitée au texte d’infobulle et ne change pas le rendu de la capture. `rustfmt --edition 2024 --config skip_children=true --check` et `git diff --check` ciblés réussissent. Aucun test automatisé n’a été exécuté. La compilation réussie a signalé l’avertissement existant sur `src/main.rs` partagé entre deux cibles et quatre avertissements `dead_code` dans Flow Browser, `windows.rs` et `terminal.rs`.
