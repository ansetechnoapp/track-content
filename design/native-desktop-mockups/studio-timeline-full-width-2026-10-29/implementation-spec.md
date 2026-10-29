# Spécification — séparateur de timeline pleine largeur intégré à la bordure

## Intention

Dans **Montage vidéo** et **Timeline**, le séparateur redimensionnable utilise la bordure supérieure de la timeline et reste déplaçable sur toute la largeur du panneau Studio. Il s’arrête au bord droit du Studio, avant le dock latéral. Le dock ne change pas. La poignée est moins visible au repos et gagne du contraste au survol.

## Contrat géométrique

- Séparateur : bordure supérieure déjà dessinée sur `panel_rect`, de x=`panel_rect.left()` à x=`panel_rect.right()` et de couleur `SEPARATOR`. Ne pas ajouter une seconde ligne indépendante au milieu de l’interstice.
- Zone de glissement : même largeur, de `content_rect.bottom()` à `panel_rect.top() + 2.0`. Les 2 points de recouvrement incluent la bordure et la poignée; la marge intérieure de la timeline est de 4 points en compact et 5 points sinon, ce qui garde les commandes hors de la zone.
- Repère au repos : deux traits horizontaux de 12 points, centrés sur la bordure à ±1 point, en `GRID`; aucune capsule, aucun fond ajouté.
- Repère actif : mêmes traits en `ACCENT` au survol ou pendant le glissement. Le curseur de redimensionnement et l’infobulle restent disponibles sur toute la largeur.
- Comportement : déplacer verticalement vers le haut augmente la hauteur, vers le bas la réduit; les bornes et le réglage partagé existants sont conservés.

## Propriétaire

`native/track-content-desktop/src/app/editing_studio_composition_ui.rs`, fonction `timeline_resize_handle`. Le rectangle du panneau provient de `draw_timeline_panel`; il s’agit du panneau Studio et non de la fenêtre Desktop complète.

## Référence et limites

Référence utilisateur : `baseline-user.png`, 1919 × 1034 px, capture reçue le 29 octobre 2026; build non identifié. La proposition intégrée est une édition déterministe de cette capture, avec l’annotation rouge nettoyée localement. La surface WebView2/CEF dans le dock n’a pas de dépendance à cette modification.

## Audit post-implémentation

- Audit du code : la zone interactive reprend les limites horizontales de `panel_rect`, du bas de `content_rect` à `panel_rect.top() + 2.0`; elle inclut la bordure et reste sous les commandes, avec une marge de 4 points en compact et 5 autrement.
- Audit du code : la bordure existante `SEPARATOR` sert de ligne pleine largeur. Deux traits de 12 points en `GRID` au repos passent en `ACCENT` au survol ou pendant le glissement. Le curseur de redimensionnement et l’infobulle couvrent toute la zone.
- La proposition intégrée a été comparée à la capture reçue : l’annotation est nettoyée localement et le dock est pixel-identique à la source. Le repère est posé au centre de la bordure supérieure.
- `rustfmt --edition 2024 --check src/app/editing_studio_composition_ui.rs` passe. Le rebuild diagnostique `cargo build --locked --jobs 2 --manifest-path Cargo.toml --bin track-content-desktop-agent-update --features gui-diagnostics` réussit avec 59 avertissements du crate; l’import inutilisé détecté dans ce fichier a été retiré.
- La capture native d’audit `editing-studio-timeline-integrated-audit-1920x1032.png` confirme visuellement les deux traits discrets intégrés à la bordure. La fixture est synthétique et n’affiche pas le dock CEF; son absence dans la capture ne permet pas de valider l’alignement runtime devant le dock ouvert. Le code borne le séparateur à `panel_rect`, le rectangle du panneau Studio. Les empreintes et détails sont dans [les preuves post-build](post-build/README.md).
- Aucun test automatisé n’a été lancé.
