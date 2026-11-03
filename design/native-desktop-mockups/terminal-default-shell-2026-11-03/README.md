# Terminal système par défaut — 3 novembre 2026

La demande retire PowerShell des sessions interactives du logiciel. Le [brief](implementation-spec.md) conserve le Terminal intégré et son bouton **+**, mais ce bouton crée maintenant directement une session. Windows résout `COMSPEC` (habituellement `cmd.exe`); Linux résout `$SHELL`.

![Proposition du panneau Terminal avec le shell Windows par défaut](mockup/terminal-default-shell.png)

## État vérifié avant modification

La [capture native baseline](baseline/capture/editing-studio-terminal.png) provient du build diagnostique courant, dans un profil et un projet synthétiques, à 1280 × 820 points egui. Elle montre la session **Terminal 1**, son état **Arrêté**, l’étiquette PowerShell et le bouton **+**. Le framebuffer egui ne comporte pas de pixels CEF/WebView2 dans la zone d’aperçu; cette zone est hors périmètre de la demande.

Le code actuel confirme que Windows propose PowerShell et `cmd.exe`, que PowerShell est l’option par défaut et que Linux utilise déjà `$SHELL` (avec `sh` en repli), malgré l’étiquette PowerShell erronée. Le menu lui-même n’a pas été ouvert dans le diagnostic; son contenu vient du code, pas d’une observation live.

## Proposition

La composition déterministe [remplace les libellés PowerShell par `cmd.exe`](mockup/terminal-default-shell.png), comme le renverrait `COMSPEC` sur la machine de capture. Elle garde la disposition et le bouton **+**. La spécification transforme son clic en création directe d’une session par défaut; l’overlay n’affirme pas que cette interaction a déjà été vérifiée.

Le constructeur diagnostique a aussi révélé une incohérence locale préexistante : `CompositionSequence` était exporté seulement sous `cfg(test)`, alors que la fixture GUI en a besoin sous `gui-diagnostics`. L’export a été rendu disponible pour ces deux configurations afin de compiler la capture; cela n’affecte pas le comportement produit.

## Capture finale après changement

Le build diagnostique `9cc81059d521a348d942dfdd4cbdd6ba0ccde034068edc1fb1502ff0394c75ac` compile avec succès; SHA-256 de l’exécutable : `bcd2fdd94517fd555d23e6ac4bd0f3fc900b114f9ef4bf74800cab43521880cc`. La [capture du build final](post-build-9cc/editing-studio-terminal.png), inspectée à 1280 × 820 points egui, montre **Terminal 1 · cmd.exe · Arrêté**, le bouton **+** encadré et une seconde session gérée par l’application. Le manifeste indique `fixtureRevisionUnchanged: true`.

Cette capture confirme les libellés et le rendu de l’écran. Le clic sur **+**, l’exécution interactive de `cmd.exe` et une session réelle Linux n’ont pas été qualifiés; le package de livraison n’a pas été testé. Aucun test automatisé n’a été lancé.

## Fichiers

- `baseline/capture/editing-studio-terminal.png` et `snapshots.json` : capture et manifeste du build de référence.
- `implementation-spec.md` : action du bouton, résolveur multiplateforme, libellés et limites de validation.
- `mockup/render_mockup.mjs` et `mockup/terminal-default-shell-overlay.svg` : composition déterministe de la proposition.
- `post-build-9cc/editing-studio-terminal.png` et `snapshots.json` : capture inspectée du build diagnostique final.
