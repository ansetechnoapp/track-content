# Studio de montage — conception et revue du build

La [spécification UI](implementation-spec.md) conserve les décisions de conception prises avant le code. Les données visuelles montrées dans les maquettes et captures sont synthétiques. [baseline-capture.png](baseline-capture.png) est la capture réelle du build avant cette modification; elle documente le shell initial.

![Maquette du Studio de montage en état de revue](studio-review-1280x820.png)

## Captures après implémentation — 12 octobre 2026

Ces trois captures proviennent du binaire Debug reconstruit avec `gui-diagnostics`, chacune dans un profil temporaire et un projet de démonstration générés pour l’essai. La vidéo de barres de couleur H.264/AAC, ses métadonnées, sa miniature, son PNG de preuve et le commentaire sont synthétiques; aucun projet ou média de production n’a été lu ou modifié.

La revue visuelle confirme l’ordre des sections, l’absence du rail Atelier dans le Studio, les colonnes rendus/lecteur/commentaires, le panneau indépendant lorsque Terminal est ouvert, les options futures désactivées et l’en-tête compact corrigé après une première capture qui montrait un chevauchement.

- [Studio, 1280 × 820](post-build-captures-2026-10-12/studio-review-1280x820-final-r5/editing-studio.png) · [manifeste](post-build-captures-2026-10-12/studio-review-1280x820-final-r5/snapshots.json)
- [Studio compact, 980 × 680](post-build-captures-2026-10-12/studio-compact-980x680-final-r4/editing-studio-compact.png) · [manifeste](post-build-captures-2026-10-12/studio-compact-980x680-final-r4/snapshots.json)
- [Studio avec Terminal en bas, 1280 × 820](post-build-captures-2026-10-12/studio-terminal-1280x820-final-r4/editing-studio-terminal.png) · [manifeste](post-build-captures-2026-10-12/studio-terminal-1280x820-final-r4/snapshots.json)

Le harnais `--gui-snapshot` capture le rendu eframe et n’inclut pas les pixels du contrôle WebView2 enfant. Le cadre vidéo est donc noir dans ces captures : celles-ci qualifient l’agencement egui et les preuves visuelles de la fixture, pas l’image décodée dans le vrai lecteur, la lecture audio, les clics ni les gestes dans une fenêtre interactive. Un brouillon sans PNG en préparation est maintenant durable : il conserve le texte et l’image/index visé, puis se complète avec le PNG exact avant l’enregistrement du commentaire. La CLI, avec son budget de ressources hérité, a indexé 72 images et retourné les images 0 à 4; elle a également retourné le commentaire à 1 seconde sur l’image 25 (index interne 24) et son PNG figé.

Les manifestes confirment le build `gui-diagnostics`, l’état inchangé de la fixture et l’absence de plans agents ou décisions humaines. Ils signalent volontairement que l’approbation utilisateur, la parité des actions et le paquet Release n’ont pas été testés. La qualification du lecteur WebView2 en fenêtre réelle et du paquet distribué reste ouverte.

## Audit technique — 12 octobre 2026

L’audit a corrigé l’application tardive d’événements WebView2 issus d’une ancienne version, le maintien possible de l’image ou du son après un changement de projet, et la reprise d’une présentation idempotente lorsque le fichier source a disparu. Les preuves PNG et miniatures sont maintenant préparées hors du thread UI; les preuves sont validées par hash. L’affichage ne relit plus la revue SQLite à chaque frame, et une correction rouverte rafraîchit immédiatement son état de sélection.

La suite Desktop avec `gui-diagnostics` passe : **320 réussis, 0 échec, 1 ignoré**. `cargo fmt --all -- --check`, le build Debug, `cargo check --offline --release`, `node --check packaging/test-gui-snapshots.mjs` et `git diff --check` passent. Le contrôle Release émet trois avertissements de variables inutilisées dans `src/terminal.rs`. La lecture WebView2 en fenêtre interactive, l’approbation humaine du cycle d’agents et la création du paquet Release restent à qualifier.
