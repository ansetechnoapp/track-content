# Agrandissement temporaire du panneau droit

## Contexte

Le 7 octobre 2026, l’utilisateur a partagé un enregistrement de 6,46 s montrant le comportement des panneaux de Codex et a demandé le même comportement dans Track Content Desktop. La vidéo a été lue à partir du fichier local fourni et examinée image par image.

## Symptôme observé

Dans la vidéo, la navigation gauche reste visible. Le panneau droit sélectionné s’étend sur la zone de travail, le panneau central étant temporairement masqué; son onglet reste ouvert dans la barre supérieure. Le geste suivant revient à la disposition côte à côte sans perdre le contenu ni l’onglet actif.

## Cause confirmée

Track Content Desktop gérait la visibilité générale du panneau droit et ses largeurs de disposition, mais n’avait pas d’état de mise au premier plan. Le rendu utilisait toujours un `SidePanel` plafonné à 420 ou 840 points, tandis que le contenu central restait affiché.

## Résolution

Ajout d’un état temporaire **Agrandir / Restaurer**, accessible depuis la barre de disposition et le menu **Affichage**. Le panneau droit actif occupe maintenant l’espace disponible après la navigation; le panneau central et les panneaux inférieurs ne sont pas dessinés durant ce mode. Leur état métier, leur visibilité enregistrée et les processus restent conservés. L’identifiant egui du panneau agrandi est distinct afin que sa grande largeur temporaire ne remplace pas la largeur normale mémorisée. Le passage à `/tools` restaure le mode normal et conserve sa WebView pleine largeur.

## Prévention

Garder l’agrandissement distinct des bascules de visibilité et de dock. Le panneau doit retrouver sa largeur côte à côte après restauration; ne pas fermer les vues centrales, les onglets ou les terminaux pour obtenir l’effet d’agrandissement. Garder le contrôle de restauration accessible dans la barre supérieure.

## Validation

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi sous bail partagé (4 096 Mio, 2 fils CPU, verrou `cargo-target:native-track-content-desktop`); cinq avertissements `dead_code` dans d’autres modules.
- `rustfmt --edition 2024 --check --config skip_children=true` sur `src/app.rs` et `src/shell_icons.rs` : réussi.
- `git diff --check` sur les fichiers de code touchés : réussi.
- Aucun test automatisé n’a été ajouté ou exécuté. La fenêtre Track Content Desktop et les bounds WebView2 après agrandissement/restauration ne sont pas observés en direct.

## Limites / risques

La vidéo prouve le comportement souhaité dans Codex, pas le rendu du binaire Track Content. La validation de compilation confirme le code, mais le clic, la restauration visuelle et le cas de la WebView intégrée restent à contrôler en fenêtre.
