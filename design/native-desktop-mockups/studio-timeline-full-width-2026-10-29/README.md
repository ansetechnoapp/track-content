# Séparateur de timeline pleine largeur — 29 octobre 2026

## Demande

La capture jointe montre la poignée de hauteur de la timeline dans **Montage vidéo**. L’utilisateur précise que le séparateur indiqué doit couvrir toute la largeur disponible **jusqu’au panneau droit**, qui doit rester intact. Le dock Navigateur garde donc sa position, sa largeur et sa hauteur. Une demande complémentaire affine ensuite le style : la bordure supérieure existante porte le séparateur et le repère central devient discret.

## Maquette pré-code

La [capture utilisateur](baseline-user.png) mesure 1919 × 1034 px. Son build n’est pas identifié. La [première proposition, archivée](history/proposal-initial-full-width-divider.png), étend le trait de x=9 à x=1273 mais conserve encore la ligne flottante et la capsule. Elle documente l’étape avant la précision visuelle; ce n’est pas la maquette actuelle.

Le script historique [render-initial-full-width.mjs](history/render-initial-full-width.mjs) reproduit cette première étape à partir de la capture source.

## Affinement visuel — demande complémentaire du 29 octobre

La demande précise que le séparateur doit se fondre davantage dans la bordure. La [proposition révisée](proposal-integrated-border.png) retire la ligne flottante et la capsule centrale : la bordure supérieure existante de la timeline porte maintenant le séparateur pleine largeur. Deux petits traits de 12 px remplacent le grip en relief; ils reprennent une teinte plus proche du fond au repos et s’accentuent au survol. Le panneau droit n’est pas retouché.

`render-integrated-proposal.mjs` repart de la capture utilisateur, nettoie l’annotation rouge dans une zone locale et pose les deux traits discrets sur la bordure. C’est le générateur de la maquette actuelle.

## Décision d’implémentation

- Réutiliser la bordure supérieure de `panel_rect` comme séparateur pleine largeur; ne pas dessiner une seconde ligne flottante dans l’interstice. Cette borne exclut le dock droit.
- Garder la zone de glissement sur toute cette largeur et dans l’interstice, en l’étendant de 2 points sur la bordure pour inclure le repère central sans recouvrir les commandes.
- Remplacer le grip en capsule de 44 × 10 points par deux traits de 12 points centrés sur la bordure, discrets au repos et accentués au survol/déplacement.
- Laisser le panneau droit, le contenu de la timeline et le reste de la mise en page inchangés.

## Vérification

Le code et la proposition ont été comparés à la capture utilisateur. La zone du dock dans la proposition est pixel-identique à la capture source; seule la séparation du Studio est restylée. `rustfmt --check`, `cargo check` et le build diagnostic avec `gui-diagnostics` réussissent.

La [capture native post-build révisée](post-build/README.md) de la fixture **Timeline** confirme le rendu des petits traits intégrés à la bordure. Elle ne dessine pas le dock CEF; l’arrêt au bord de ce dock est établi par la borne `panel_rect`, pas par une capture runtime avec dock ouvert. La fenêtre live examinée au début était sur une autre vue et le dock y était masqué.
