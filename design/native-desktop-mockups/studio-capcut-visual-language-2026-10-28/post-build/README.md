# Preuve de non-régression — autres écrans — 28 octobre 2026

Cette note documente la comparaison avant/après de l’écran **Accueil** demandée par le contrat de non-régression : « les autres écrans restent identiques au pixel près, prouvé par capture avant/après ».

## Fichiers et empreintes

| Rôle | Fichier | Taille | SHA-256 |
|---|---|---|---|
| Avant (pré-vague) | [`../baseline/90-other-screen-accueil-1920x1032-before.png`](../baseline/90-other-screen-accueil-1920x1032-before.png) | 1920 × 1032 | `8ebefa537dbe0dd1d3ea35ead07c9acdc7664d396213677ee72f4d974235f395` |
| Après (post-vague) | [`90-other-screen-accueil-1920x1032-after.png`](90-other-screen-accueil-1920x1032-after.png) | 1920 × 1032 | `8ebefa537dbe0dd1d3ea35ead07c9acdc7664d396213677ee72f4d974235f395` |

Les deux fichiers sont **octet pour octet identiques** : le diff pixel est nul sur les 1 981 440 pixels, sans région exclue.

## Méthode

1. Fenêtre live 1920 × 1032, projet `Expérience avec une bouteille Mirinda` (`projet-777d310e-…`), même profil local que la capture « avant » du 28 octobre 2026 à 02:17.
2. Binaire après vague : `target/debug/track-content-desktop.exe`, construit à 03:28, SHA-256 `676d4046596f786b5f6c7857358dad52f4b4c53aa203edc5ebcabea78ae90217` (voir [`../after/timeline/snapshots.json`](../after/timeline/snapshots.json)) ; fenêtre démarrée à 03:29.
3. Navigation vers l’écran **Studio de montage**, vue **Texte & audio**, pour exécuter `install_fonts` et `apply_studio_theme` (c’est le point de fuite potentiel vers les autres écrans).
4. Retour à **Accueil**, fermeture du sélecteur de projet (Échap), masquage du panneau de droite avec `Ctrl+J` pour rétablir la largeur pleine de la capture « avant ».
5. Capture du framebuffer egui via `node agent-control.mjs snapshot` — 1920 × 1032, `pixels_per_point = 1`.
6. Comparaison brute avec `sharp` : 0 pixel différent, delta de canal maximal 0, sur toute l’image.

Contrôle complémentaire : une capture d’Accueil avec panneau visible, prise avant puis après la visite du Studio, donne le même SHA-256 (`d3e8c2e47093569c9fb7773f86d260afdb7f05a1fe1f7105e306ebc5a9d2ce02`). La visite du Studio n’installe donc aucun état visuel global persistant — les familles `studio-ui` / `studio-bold` / `studio-mono` sont ajoutées sans remplacer `Proportional` ni `Monospace`, et `apply_visuals` ne modifie que le `Style` de l’`Ui` du Studio.

## Portée

- L’écran Accueil est capturé sans panneau latéral : aucun pixel WebView2 n’entre dans la comparaison.
- La preuve directe couvre **Accueil**. Pour les autres écrans, la preuve reste structurelle : aucun fichier hors périmètre n’a été modifié (`git diff cd87b507..e785711d`), `src/ui_theme.rs` est inchangé, et les deux mécanismes globaux possibles (polices, style) sont neutralisés comme décrit ci-dessus.
- L’état de la fenêtre live a été restauré ensuite : panneau visible, destination **Studio de montage**, vue **Texte & audio**.
