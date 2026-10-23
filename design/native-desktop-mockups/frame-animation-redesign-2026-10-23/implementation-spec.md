# Spécification — Animation des captures CapCut

**Statut :** implémentée et capturée en live dans le bundle `dd195e584e9fdce54d334b3ef2e85dc75c4548fe3561999cae1aa095610a0ebb` le 23 octobre 2026.

## Écran et preuve

- Écran propriétaire : `native/track-content-desktop/src/app/frame_animation_ui.rs::frame_animation_module_screen`.
- Même projet et même viewport avant/après : « Une minute pour commencer », `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId` `94D1C057-99FA-46FE-BF50-E5D052FBC705`, 1280 × 820 px, DPR 1.
- Les captures avant sont celles du Desktop live du 23 octobre 2026; les captures après proviennent du nouveau bundle compilé et relancé. Les fichiers `after-hidden-live.png` et `after-visible-live.png` sont des captures du framebuffer natif, pas des rendus de maquette.
- La vue avec panneau garde le dock droit d’environ 784 px et la zone centrale d’environ 412 px. Le framebuffer egui n’enregistre pas les pixels de la surface CEF intégrée.

## Correspondance des contrôles

| Contrôle | Changement appliqué | État conservé |
|---|---|---|
| Projet actif verrouillé | Contexte compact en ligne | Nom, IDs, titres Studio/CapCut et bouton de changement |
| Capture de la timeline | Carte dans la colonne source | Mode `single`, densité `Auto · 2 images/s`, durée 5 s, audio décoché |
| Vidéos visibles dans le brouillon | Carte sous la capture de timeline | « Aucun rapport chargé. » et bouton d’inspection |
| Six templates et réglages | Éditeur dominant; grille de choix et contrôles alignés | `Flipbook rapide`, mise en page `flipbook`, ordre `chronological`, intensité `0.80`, mouvement `none`, transition `cut`, espacement `0`, 12 images fortes, fond `#09090b`, accent `#f8fafc` |
| Importer/exporter JSON | Deux blocs placés en bas de l’éditeur | Commandes et valeurs conservées |
| Sortie | Carte sous la zone de travail | 30 captures prévues, timeline 0.0 s, sortie 5 s, piste `Animation des captures`, insertion en fin du montage |
| Actions natives | Carte sous la sortie | Les commandes et leurs aides restent raccordées; aucune n’a été déclenchée |
| Panneau droit partagé | Mise en page centrale responsive | Dock inchangé; colonnes empilées sous 760 px de largeur centrale |

## Delta visuel mesuré

1. Le contexte projet passe de 144 px à 1280 px dans l’ancienne capture, à environ 90 px dans la nouvelle vue sans panneau.
2. Sans panneau, « Capture de la timeline » et « Vidéos visibles » forment la colonne gauche; « Templates et réglages » prend l’espace restant à droite.
3. Les six choix de template passent d’une rangée à une grille 3 × 2 à largeur normale; ils se replient en deux colonnes quand la zone centrale est étroite.
4. Les champs de template sont disposés en colonnes; Intensité, Mouvement, Fond et Accent gardent des contrôles séparés.
5. Estimation, piste et insertion sont regroupées dans une carte « Sortie »; les actions natives se trouvent sous cette carte.
6. Quand le panneau est visible, la largeur centrale mesurée est 412 px; les sections se placent les unes sous les autres et restent dans le défilement vertical au lieu d’être coupées horizontalement.

## Captures

- [Avant, panneau masqué](baseline-no-panel-live.png) · [Après live, panneau masqué](after-hidden-live.png) · [Comparaison](comparison-panel-hidden.png).
- [Avant, panneau visible](baseline-panel-visible-live.png) · [Après live, panneau visible](after-visible-live.png) · [Comparaison](comparison-panel-visible.png).
- Les maquettes `after-hidden.png` et `after-visible.png` sont archivées comme propositions statiques antérieures à l’implémentation.

## Limites de la preuve

Le statut « Aucun rapport chargé. » est réel. Aucune source média, estimation différente ou résultat n’a été inventé; aucun job d’extraction CapCut, précontrôle, rendu ou insertion n’a été déclenché. Les champs de densité manuelle, timecode manuel, précontrôle et résultats restent conditionnels et conservent leur logique existante; ils ne sont pas rendus dans l’état capturé. Dans la capture avec dock, la zone CEF blanche ne prouve pas le contenu du navigateur interne, car les pixels CEF sont séparés de la capture egui.

Le build a réussi avec `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs`; le binaire publié porte le SHA-256 `a8e62d6d3919ab539bf70f59b6f4db0ea8b0ef0c9ce0ba7b23cd33e32d2446fb`. Aucun test n’a été lancé.
