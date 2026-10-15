# Icônes seules pour les actions du Navigateur — 15 octobre 2026

**État :** implémenté et capturé en fenêtre depuis le build diagnostic `a3cb5d306651e7675f849fde96b70417d45be2702acf92f2d47f6be9bf31def6`.

## Écran et comparaison de référence

- Écran : **Navigateur intégré**, bandeau Flow du plein écran, cible **Une minute pour commencer**.
- Capture : [image jointe sans annotation, 1920 × 1039](baseline-user.png); [variante avec les trois flèches rouges](baseline-user-annotated.png).
- Le code de `navigator_toolbar_ui` dans `src/sites.rs` correspond à l’image : actions Flow **Sélectionner les médias** puis **Importer (0)** à gauche de **Favoris**, puis le bouton de retour à droite. Les deux actions Flow font 128 × 32 et 74 × 32 px; Favoris fait 84 × 32 px. Les boutons Flow sont désactivés dans l’état montré.
- Dans `src/sites/flow_browser/ui.rs`, les mêmes actions gardent leurs gardes de disponibilité et leurs commandes de sélection, import et reprise. L’image confirme la disposition et les libellés; elle ne prouve pas l’action des contrôles.

## Proposition

![Maquette du bandeau Flow avec boutons à icône seule](proposition-visuelle.png)

La proposition conserve le bandeau, la cible, le bouton Retour, le contenu Chromium et l’avertissement de la capture. Elle remplace les trois contrôles pointés par une icône de sélection média, une icône d’import et un signet. Les actions Flow restent conditionnelles comme avant; le contour corail indique toujours une sélection active. L’icône Import devient Actualiser pendant une vérification d’import en reprise. Le nombre sélectionné passe dans l’infobulle afin que le bouton lui-même ne contienne que l’icône.

Voir [la spécification détaillée](implementation-spec.md) et le [SVG source](proposition-visuelle.svg). La maquette a été composée à partir de la capture utilisateur et des formes d’icônes du code source; c’est une proposition déterministe, pas une capture du build.

## Validation après modification

La [capture egui post-build 1280 × 820](post-build-a3cb-egui-1280x820.png) provient de la session `d7bcd722-264d-4851-b2d8-54c13583c8ac`, ouverte avec l’exécutable dont le SHA-256 est `a3cb5d306651e7675f849fde96b70417d45be2702acf92f2d47f6be9bf31def6`. Elle montre les trois boutons réduits à 32 × 32 px, alignés à droite; **Retour** garde sa place, le signet reste actif et les actions Flow sont désactivées dans cet état. Aucun libellé visible n’est conservé dans ces boutons. La cible **Une minute pour commencer** reste lisible.

Comparaison visuelle : la capture post-build correspond à la maquette et au code sur l’ordre, l’alignement, les dimensions et les états montrés; aucun chevauchement ni découpage des icônes n’est visible. `agent-control snapshot` capture le framebuffer egui et exclut le HWND enfant CEF. Les infobulles, l’état de sélection active, l’icône Actualiser et le parcours réel d’import sont confirmés par le code, pas par cette capture. Aucune authentification Google ni import média n’a été déclenché.

`Build-AgentUpdate.mjs --diagnostics` a compilé le binaire. `rustfmt --check` réussit sur `shell_icons.rs` et `flow_browser/ui.rs`; pour `sites.rs`, il signale une ligne préexistante à reformater hors de cette modification. `git diff --check` passe. Aucun test n’a été lancé.
