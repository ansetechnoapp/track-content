# Studio de montage — Médias allégé, timeline ancrée à droite, cartes Templates — 20 novembre 2026

Dossier de preuves du lot décrit dans la
[référence UI](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md#studio-de-montage--carte-opentoonz-retirée-des-médias-barre-de-timeline-ancrée-à-droite-et-cartes-templates--20-novembre-2026) :
retrait de la carte OpenToonz du panneau **Médias** au profit de **+ Importer → Animation OpenToonz ▸**,
suppression de la constante `450.0` au profit d’un layout `right_to_left`, et refonte des cartes de
l’onglet **Template → Scènes** sur le modèle des panneaux Quiz et Effects.

Toutes les images sont des **captures diagnostiques synthétiques** (`--features gui-diagnostics`,
données fabriquées par le harnais, aucune fenêtre Desktop vivante pilotée, aucun média utilisateur).

## Preuves

Exécutable commun aux trois captures :
`b6ccf3c064a4db0d4b22871bd145f2bd04d7623487d64512886582682dda456b` (`target/debug/track-content-desktop.exe`, feature `gui-diagnostics`).

| Dossier / fichier | Fixture | Viewport | SHA-256 du PNG | Ce qu’elle qualifie |
|---|---|---|---|---|
| `postbuild/diagnostic-media-1280x820/` | `missing-media` | 1280 × 820 | `b10ae4255f5208ec48736999415216505005184cbdd24cbb002d027e93abe9a0` | Plus aucune carte OpenToonz dans **Médias** : la liste des sources démarre après **Habiller en B-roll** ; la barre d’outils de timeline tient sur une rangée, groupe droit collé au bord. |
| `postbuild/diagnostic-motion-templates-1920x1080/` | `motion-templates` | 1920 × 1080 | `c00381978366d14ca46a860cb67e3bdb8b747bd219d743e0d96a30299e2abe54` | Grille 4 colonnes, badge formats + durée en haut à gauche, pastille `(+)` en bas à droite, nom sous la vignette, pilule de filtre. |
| `postbuild/diagnostic-motion-templates-1280x820/` | `motion-templates` | 1280 × 820 | `b88032a995b4a1c2e9074ef4f3ad00749a254a84c3dd47530bf7cfb5815cfb04` | Même panneau à largeur réduite : `cols` reste borné à 2…4, les noms débordent en « … » sans chevaucher la carte voisine, la vignette clippée n’envahit plus le libellé. |
| `baseline/comparaison-medias-avant-apres.png` | — | 2 × 440 × 430 | — | Moitié gauche : capture **Médias** du 5 novembre 2026 (carte OpenToonz présente). Moitié droite : capture du 20 novembre, même panneau, carte retirée. |

## Reproduire

```powershell
cargo build --locked --features gui-diagnostics --bin track-content-desktop
node native/track-content-desktop/packaging/test-gui-snapshots.mjs `
  --executable "$PWD/native/track-content-desktop/target/debug/track-content-desktop.exe" `
  --output-dir "$PWD/work/capture-templates" --working-dir "$PWD" `
  --surface editing-studio-montage-video --studio-fixture motion-templates --size 1920x1080
```

`--output-dir` doit désigner un dossier inexistant. La fixture `motion-templates` force
`TRACK_GUI_STUDIO_MOTION_FIXTURE=1`, que `app_state.rs` traduit par
`composition_panel = EditingStudioCompositionPanel::Template` (même câblage que `skills`,
`effects` et `quiz`).

## Ce que ces preuves ne qualifient pas

* Les clics dans le sous-menu **+ Importer → Animation OpenToonz ▸** : aucune capture ne déplie un
  menu, le harnais ne pilote que des états statiques.
* Le dépôt à la souris d’un gabarit sur la timeline et l’insertion par clic : gestes non rejoués.
* Les états survol et glissement des cartes, et la pilule de filtre à l’état actif.
* L’écart de « trou » avant/après sur la barre de timeline : la capture de référence du 5 novembre
  a une autre disposition verticale, ses bandes ne sont pas comparables pixel à pixel. Ce qui est
  mesuré ici, sur le build corrigé, c’est l’ancrage lui-même : dernière colonne éclairée à
  `x = 1267` sur 1280 et `x = 1907` sur 1920, soit 12 points du bord — la marge interne de
  l’icône — sur les deux viewport.
