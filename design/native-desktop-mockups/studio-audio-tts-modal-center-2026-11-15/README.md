# Studio Audio — restaurer le modal centré — 15 novembre 2026

## Références utilisateur

- [État avec voile sombre et générateur](target-reference-user.png) — capture fournie par l’utilisateur, 1279 × 833 px; build et échelle inconnus. Elle sert de référence visuelle pour le voile local et le panneau du générateur.
- [État régressé](regression-capture-user.png) — capture fournie par l’utilisateur, 1259 × 815 px; build et échelle inconnus. Le générateur est ancré en haut à droite et aucun voile n’est visible.
- [Aperçu vidéo devant le modal](preview-over-modal-user.png) — nouvelle capture fournie par l’utilisateur, 1259 × 815 px; elle montre le modal centré et voilé, mais l’aperçu vidéo natif masque plusieurs champs.
- [Baseline synthétique avant correction](baseline-1280x820/editing-studio-audio.png) — fixture `editing-studio-audio`, build `gui-diagnostics`, viewport demandé et PNG de 1280 × 820. Elle confirme dans le binaire diagnostique pré-correction le panneau en haut à droite sans voile.
- `agent-control.mjs status` indique qu’aucune session Desktop n’est ouverte. Ces captures ne sont donc pas des observations live vérifiées.

Les images servent à comparer l’apparence. La position exacte se déduit des bornes du Studio dans le code, pas des pixels seuls.

## Contrat de conception

La fenêtre **Générer une voix** reste une modale propre à l’atelier Audio. Son rectangle propriétaire est `overlay_bounds = studio_bounds ∩ ctx.content_rect()`. Le voile noir semi-transparent couvre exactement ce rectangle; le shell global et un dock frère restent visibles. Le panneau est centré sur `overlay_bounds.center()` à chaque frame, puis contraint à ces mêmes limites.

La largeur maximale reste 480 points et suit la largeur disponible avec 16 points de marge de chaque côté. La hauteur maximale est `min(540, overlay_bounds.height() - 32)`; le contenu central garde le défilement. Les champs, sélecteurs Edge TTS / Google Gemini, modes Voix unique / Duo, génération, fermeture, Échap et fermeture par clic extérieur conservent leurs contrats.

Pendant l’ouverture du modal, le lecteur vidéo natif doit aussi être masqué. Le rectangle renvoyé par l’atelier pilote sa fenêtre séparée, qui peut rester au-dessus de l’interface egui même quand le panneau modal est peint au premier plan.

Le relâchement qui ouvre la modale ne doit pas la fermer dans cette même frame. Un clic extérieur dans la portée du Studio ferme la modale et ne déclenche pas le contrôle situé dessous.

## Comparaison au code avant correction

Avant la correction, `native/track-content-desktop/src/app/editing_studio_audio_ui/tts_generation.rs` dessinait le panneau comme une `Area` ancrée `RIGHT_TOP` et ne peignait ni scrim ni surface de capture. Le commit antérieur `a3e2d8e1` montre le panneau centré, le `BACKDROP` et la fermeture extérieure bornée. La capture régressée correspond à l’implémentation présente au début de cette tâche; l’identité exacte du binaire reste inconnue.

## Correction source

L’`Area` du générateur est ancrée avec `CENTER_CENTER` et `Vec2::ZERO`, puis contrainte à `overlay_bounds`; egui centre donc la fenêtre dans ces bornes à chaque frame, y compris au redimensionnement. Le `BACKDROP` et sa surface de capture couvrent uniquement ces bornes; le clic extérieur, Échap et le garde du frame d’ouverture sont conservés. Le plafond de hauteur à 52 % trouvé pendant l’audit est remplacé par `min(540 points, hauteur disponible moins 32 points)`, avec défilement au-delà. Une nouvelle capture utilisateur a ensuite révélé que l’aperçu vidéo natif recouvrait les champs du modal. Les vues Audio large et compacte renvoient maintenant `None` pour le rectangle du lecteur pendant qu’un modal TTS est ouvert; l’éditeur applique aussi ce masquage lorsque le générateur est ouvert depuis une autre vue. La fermeture extérieure fonctionne pour Edge TTS, Gemini et la revue d’un rendu.

## Évaluation

- Les deux captures utilisateur montrent les mêmes modes et fournisseurs; le code avant correction correspond au placement ancré à droite et à l’absence de voile de la seconde capture. Le premier écran est conservé comme référence visuelle du voile et de la fenêtre.
- Le build diagnostique final a été compilé après toutes les corrections avec `cargo build --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop-agent-update --features gui-diagnostics`, sous le verrou canonique `cargo-target:native-track-content-desktop`. Il a réussi; seul avertissement : `append_session_log` est inutilisé dans `src/tools_web_workspace.rs`, hors du changement modal.
- Les tests ciblés TTS ont réussi : **26 passés, 0 échec, 0 ignoré**. Cela comprend le nouveau test `native_preview_tests::tts_modal_suppresses_the_native_preview_rect` et les vérifications de fermeture/portée du modal. `rustfmt --check` sur les quatre fichiers Rust touchés et `git diff --check` passent.
- [Capture post-build 1280 × 820](post-audit-gemini-1280x820/editing-studio-audio.png) et [son manifeste](post-audit-gemini-1280x820/snapshots.json); [capture post-build compacte 980 × 680](post-audit-gemini-compact-980x680/editing-studio-audio-compact.png) et [son manifeste](post-audit-gemini-compact-980x680/snapshots.json). Inspection visuelle des deux images : onglet Google Gemini visible, modal centré dans le Studio, voile sombre visible, champs non masqués par l’aperçu. Les SHA-256 des PNG et du binaire sont enregistrés dans les manifestes.
- Les images post-build proviennent du binaire diagnostique et d’une composition synthétique; aucune session Desktop live n’était disponible. Les manifestes laissent donc `humanApprovalTested`, `actionParityTested` et `releasePackageTested` à `false`. Les captures utilisateur ont une identité de build inconnue. La référence canonique est [l’inventaire UI du Studio](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md#studio-audio--périmètre-de-la-fenêtre-tts--10-novembre-2026).
