# Captures post-build — Texte & audio

Build diagnostique natif recompilé après l’ajustement du panneau compact. SHA-256 de `track-content-desktop.exe` : `55E319F34A90A43EF0E77C19F6758A257368E7E1E7A7E073385A7B2AB0BD86F7`.

## Captures

- [Grand écran — 1920 × 1028 points egui](wide-1920x1028/capture/editing-studio-text-audio.png) · [manifeste](wide-1920x1028/capture/snapshots.json)
- [Compact — 980 × 780 points egui](compact-980x780/capture/editing-studio-text-audio-compact.png) · [manifeste](compact-980x780/capture/snapshots.json)

La vue large montre l’inspecteur créatif, les trois propositions et la partition. La vue compacte sélectionne l’Inspecteur dans les onglets **Script / Aperçu / Inspecteur**; la rangée A/B/C et la partition restent visibles en dessous. Le contenu de l’inspecteur défile dans son panneau.

Les deux captures proviennent d’une composition de diagnostic synthétique, sans MP4 de proposition terminé. Les statuts affichés sont en attente, en cours et en échec; **Comparer** est désactivé. L’aperçu central est noir dans cette fixture. Les manifestes indiquent `fixtureRevisionUnchanged: true`, `visualInspectionComplete: true`, `actionParityTested: false` et `releasePackageTested: false`.

Le build `gui-diagnostics` et les captures framebuffer ne valident pas le package Release, les interactions souris, la lecture d’un MP4 réel ou son audio, ni les pixels enfants CEF/WebView2. Ils ne prouvent pas non plus la disponibilité d’un rendu HyperFrames.
