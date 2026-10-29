# Capture native post-build — 29 octobre 2026

La [capture](editing-studio-timeline-1920x1032.png) est issue du binaire diagnostique compilé depuis cette source, surface `editing-studio-timeline`, viewport egui 1920 × 1032. Le projet est la fixture synthétique `gui-fixture`, lancée sous un profil temporaire séparé.

- Commande de build : `cargo build --locked --jobs 2 --manifest-path Cargo.toml --bin track-content-desktop-agent-update --features gui-diagnostics`
- SHA-256 du binaire : `B80419B673D8351D68025A98C7BB6E3D814FA6933EB0ED0D83DBE99784407355`
- SHA-256 de la capture : `F0699EFD349563985493B3F43D33559313BEEE9868EA52AE1AF92E6EDB26F399`

La capture montre le trait rendu sur toute la largeur disponible du Studio et le grip central conservé. Le diagnostic ne dessine pas le dock CEF à droite; l’arrêt visuel au bord de ce dock n’est donc pas couvert par cette capture. Le code borne le trait à `panel_rect`, le rectangle du panneau timeline du Studio.

## Affinement intégré à la bordure — première compilation du 29 octobre 2026

La [capture révisée](editing-studio-timeline-integrated-1920x1032.png) provient du build de diagnostic après remplacement de la capsule par deux traits discrets fusionnés à la bordure supérieure. Dimensions : 1920 × 1032 px. Le binaire `track-content-desktop-agent-update.exe` a été compilé avec `gui-diagnostics`.

- Commande de build : `cargo build --locked --jobs 2 --manifest-path Cargo.toml --bin track-content-desktop-agent-update --features gui-diagnostics`
- Résultat : build réussi en 4 min 01 s; 60 avertissements du crate.
- SHA-256 du binaire : `2DB0F4615F35F5CC51B4DC4397388F579F054842703BECFE3DFD96E6183FCA8A`
- SHA-256 de la capture : `5343BE2A891E568FE48D35A04F010AB43A49C118BB4055C623E2978868BB8DE9`

Le séparateur est borné par `panel_rect`, qui appartient au panneau central Studio. Cette fixture synthétique n’affiche pas le dock CEF; l’alignement au bord d’un dock ouvert n’est pas visible dans cette capture.

## Audit et rebuild — 29 octobre 2026

Après l’audit, un import Rust inutilisé a été supprimé et les propositions initiales ont été archivées pour éviter toute confusion avec le design retenu. Le [nouveau snapshot](editing-studio-timeline-integrated-audit-1920x1032.png) provient du rebuild et conserve le même rendu intégré. Dimensions : 1920 × 1032 px; sortie `--gui-snapshot` réussie (code 0).

- Résultat : build réussi en 3 min 48 s; 59 avertissements du crate.
- SHA-256 du binaire : `D6E47573E690497215EA86ABC237D0B496EDBD45C48470D77B0F29F36E513639`
- SHA-256 de la capture : `80E2489C9356A842685C1196D847ABD87EF0DD30E6D705E9A18FCBE2D931B5DB`

Comme la première capture native, cette fixture synthétique n’affiche pas le dock CEF. La maquette appliquée à la capture utilisateur conserve toutefois la zone du dock pixel pour pixel.
