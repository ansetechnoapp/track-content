# Commandes globales dans la barre de titre — 19 octobre 2026

![Maquette de la barre de titre avec les quatre commandes déplacées depuis la barre supérieure](mockup-titlebar-work-controls-1920x78.png)

**Écran et état :** Studio de montage ouvert, panneau Navigateur affiché à droite, commandes de fenêtre au repos. Le panneau droit est sélectionné; l’ancrage inférieur est désactivé dans cet écran.

**Viewport :** capture live 1920 × 1028 à 1 pixel par point; bande montrée ici recadrée à 1920 × 78 pixels. La barre de titre conserve ses 38 points. La maquette place quatre boutons de 32 × 30 points juste avant réduire/agrandir/fermer, avec 4 points d’écart, et laisse « + » sur la rangée des onglets.

## Comparaison du code et de la capture

Le 19 octobre, `agent-control.mjs status` a observé la fenêtre active dans `editing-studio`, avec le dock droit visible sur **Navigateur**, à 1920 × 1028. Le snapshot egui live est sous le profil Desktop à `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\e4af309349f4bf0049a842d564d515ddb5cb0a53ddd6d34169630561e6b30a5d.png` (SHA-256 `b39b8004fce9f87691fe0e48afeeb75330c35b67d13a57001f7b69b89723b291`). Le processus est `target/agent-updates/07e4a12a060feaf0db9e8d66176169076e9c684346f9fd431b96b061482fb0cc/track-content-desktop.exe`; la fenêtre ne publie pas son identifiant de build. Le snapshot contient le framebuffer egui seulement, pas les pixels de la fenêtre enfant CEF. La capture reçue dans la conversation montre Google dans cette même surface; elle sert à confirmer le contexte visuel, tandis que le snapshot live confirme le shell.

Dans la capture live, l’ordre de gauche à droite est **Navigateur**, **Contexte actif**, « + », **À droite** et **En bas**. Les quatre flèches rouges pointent Navigateur, Contexte actif, À droite et En bas; elles laissent « + » sur la rangée inférieure. `window_titlebar` dessine déjà les menus à gauche et les commandes système à droite. Le fichier courant `shell_ui.rs` a été modifié à 12 h 37, après la construction du binaire observé à 11 h 23; son séquencement actuel n’est donc pas représenté par ce rendu. La comparaison reste fiable pour reconnaître les actions et l’état sélectionné, pas pour affirmer l’ordre exact du code en cours.

## Maquette proposée

La barre sombre, les menus existants et les contrôles Windows restent à leur place. Les boutons gardent leurs icônes, états sélectionné/désactivé, infobulles et actions. Ils s’alignent dans cet ordre avant les contrôles Windows : **Navigateur**, **Contexte actif**, **À droite**, **En bas**. « + » reste dans la barre des onglets pour conserver l’accès aux vues du panneau partagé. Outils web garde sa barre spécialisée; la ligne propre à cette surface n’est pas dupliquée dans le titre.

**Revue de la maquette :** comparée au code courant et au bandeau live recadré. Elle montre les quatre icônes une seule fois dans le titre, l’état sélectionné de **À droite**, l’état désactivé de **En bas**, et « + » seul dans la rangée inférieure. Les commandes Windows et les menus restent inchangés. L’ordre inférieur reflète le résultat attendu après retrait des quatre contrôles; l’ordre du binaire de départ n’est pas pris comme référence de source.

## Correction de l’interprétation et revue du code

La première intervention avait pris le « + » pour le bouton à déplacer. La capture suivante montre quatre flèches rouges; elle désigne **Navigateur**, **Contexte actif**, **À droite** et **En bas**. Le « + » n’est pas visé. Le changement erroné de position du « + », son entrée de référence et sa maquette ont été retirés. Le menu « + » garde sa position et ses actions; seules les quatre commandes ciblées passent dans la barre de titre Windows. La revue post-build est consignée ci-dessous après la reconstruction.

La [spécification d’implémentation](implementation-spec.md) donne les correspondances et les critères de revue. `render-mockup.ps1` régénère l’image à partir de la capture live recadrée `baseline-live-shell-1920x78.png`.

## Audit post-build

La capture [native diagnostique en 1920 × 1028](post-audit/editing-studio-1920x1028.png) est issue du binaire reconstruit avec `gui-diagnostics`, surface synthétique `editing-studio`, profil isolé sous TEMP. Elle montre une seule rangée des quatre boutons dans la barre de titre, avant les commandes Windows, et le « + » toujours à droite de la rangée des onglets. Le rendu egui ne contient pas les pixels CEF/WebView2; cette fixture est projectless et ne reproduit donc pas la page Google ni le dock Navigateur de la capture utilisateur.

Le SHA-256 du PNG est `1DD8A19C4DFA9F405BD68CF14C2A8EBCE3610164CC1BBAE3131457467C22E48A`. `cargo check --locked --offline --jobs 2 --bin track-content-desktop` et `cargo build --locked --offline --jobs 2 --features gui-diagnostics --bin track-content-desktop` réussissent; le build de capture émet 13 avertissements non bloquants dans d’autres parties du crate. `git diff --check` passe. `rustfmt --check` reste en échec sur trois écarts préexistants d’ordre d’imports dans `shell_ui.rs`, hors des lignes de cette modification. Aucun test automatisé ni clic/drag interactif n’a été exécuté.

## Vérification avec le profil Desktop existant

Le bundle `422569fa40d3852f512815956cda1b1f1c5bc4402869df23d9c9b620816b94b9` a été activé et lancé après fermeture normale de l’ancienne fenêtre. Il a restauré **Studio de montage**, le même projet et le dock **Navigateur**. La fenêtre a ensuite été réagrandie comme avant la relance. Le snapshot egui post-build à 1920 × 1028 confirme les quatre icônes dans l’ordre prévu, juste avant les commandes Windows; « + » reste sur la rangée des onglets. Voir [la capture](post-build-titlebar-work-controls-1920x1028.png), SHA-256 `51aa7003e6ab7b9452fe7df9d91a5d1f183b4dd5da56229d8d13736454f29081`.

Le snapshot est le framebuffer egui; les pixels de la fenêtre enfant CEF ne sont pas inclus. Cette vérification porte sur la position des contrôles et du « + »; aucun clic métier n’a été exercé.

**Statut :** implémenté, bundle activé et disposition vérifiée sur le profil Desktop relancé.
