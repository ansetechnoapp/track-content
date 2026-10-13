# Retirer le raccourci Outils web du rail — 13 octobre 2026

## Demande

La flèche verte de la capture utilisateur vise l’icône **Outils web** du rail. Retirer cette entrée pour ne pas afficher le même accès dans le rail et dans le sélecteur des espaces. L’utilisateur demande le retrait de l’icône, pas celui de la surface Outils web.

## Comparaison code et capture avant modification

- Capture du build diagnostic courant : [Sites et médias, 1920 × 1058](../sites-browser-to-dock-2026-10-12/post-build/sites-media-search-1920x1058-final-20261013/sites-media-search.png), binaire `gui-diagnostics` SHA-256 `2fb6a6b0e63a75d357e619b54fbdee26237cc2e3303a9e3662f3faed25c2e6a5`, fixture projet synthétique active.
- La capture montre le rail avec, dans l’ordre, Accueil, Projets, Importer, Nouvelle production, Opérations et résultats, **Outils web**, Paramètres, puis Sites et médias sous un séparateur. Le sélecteur fermé affiche `Atelier natif`.
- Le code correspondant est `native/track-content-desktop/src/app/shell_ui.rs::NAVIGATION_RAIL_ORDER`; l’entrée visée est `Screen::Tools` avec `Icon::Tools` et l’infobulle `Outils web`. Le menu supérieur garde séparément l’option `Outils web`; les onglets et routes `Screen::Tools` sont aussi utilisés ailleurs.
- La capture utilisateur du 13 octobre sert à identifier la cible par sa flèche. Elle provient d’un build antérieur au déplacement du navigateur Sites et n’est pas utilisée comme preuve de l’écran central actuel.

## Proposition pré-code

- [Maquette après retrait](proposed-tools-rail-removed.png) : copie déterministe de la capture courante, avec uniquement la rangée Outils web retirée; Paramètres, le séparateur et Sites sont déplacés vers le haut d’une rangée. Le rail Sites reste sous Paramètres et le sélecteur du haut reste intact.
- [Script de composition](render_mockup.ps1) : repart de la capture de référence. L’image est une maquette, pas une capture d’une version modifiée.

Comparaison de la maquette avec la capture : les icônes, libellés, données et disposition hors rail sont inchangés; Outils web est le seul accès retiré du rail. Sa route via le sélecteur et ses onglets reste dans le code. Le trait horizontal au-dessus de Paramètres conserve la séparation de groupe.

Voir la [spécification d’implémentation](implementation-spec.md) et la revue post-build ci-dessous.

## Revue post-implémentation

Le changement retire uniquement `Screen::Tools` de `NAVIGATION_RAIL_ORDER`. Le sélecteur supérieur, les onglets, le WebView2 et les routes Outils web sont préservés. Paramètres reste dans le groupe séparé et Sites et médias demeure la dernière destination du rail, sous Paramètres.

- [Capture post-build de Sites et médias — 1920 × 1058](post-build/sites-media-search-1920x1058/sites-media-search.png), produite par le binaire `gui-diagnostics` SHA-256 `1a30807142716c8d200e523d6f29338b16f8d9b44fafe6b1cf92f6c9700dc5be`.
- Inspection visuelle : l’icône Outils web n’apparaît plus; Paramètres et Sites remontent d’un emplacement; le sélecteur fermé affiche `Atelier natif`. La capture montre une fixture projet synthétique et n’exerce pas les clics du sélecteur ou des onglets.
- Compilation ciblée réussie avec `cargo build --locked --offline --jobs 1 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`. Cargo a signalé que `src/main.rs` figure dans les cibles `track-content-desktop` et `track-content-desktop-agent-update`; le binaire diagnostique est néanmoins produit.
- `rustfmt --edition 2024 --check` passe. Aucun test automatisé ni package Release n’a été exécuté.
