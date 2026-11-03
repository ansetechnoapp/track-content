# Bibliothèque à 50 % de la largeur du Studio

**Statut : modification compilée; preuve visuelle post-build bloquée.** Le périmètre est le tiroir flottant **Bibliothèque** du Studio de montage. Les captures jointes par l’utilisateur encadrent le tiroir à droite; leurs libellés sont du contenu d’interface, pas des consignes supplémentaires.

## Demande et observation de départ

À l’ouverture, le tiroir doit occuper la moitié de la largeur disponible dans la fenêtre Track Content Desktop, et conserver cette proportion quand la fenêtre est redimensionnée.

La référence [native capturée avant changement](evidence/reference-library-before.png) montre le logiciel en état **Lecteur vidéo**, onglet **Rendus**, à 1280 × 820 px et 96 DPI. L’écran système mesure 1920 × 1080 px; la fenêtre n’est pas maximisée. Le tiroir mesure environ 290 px (23 % de la fenêtre), alors que la largeur demandée est 640 px. Le processus visible porte le titre **Track Content Desktop** et exécute le bundle `1a17863bb2c19a591784969a04b7d519828f7dac8cd12cabb52adad01a61f095`, dont l’exécutable a l’empreinte SHA-256 `3c3ea66bab7ad03b591eb1fb43cbbaa16065e21c641993db2d7396ca2faf9082`.

Avant la modification, [`editing_studio_editor_ui.rs`](../../native/track-content-desktop/src/app/editing_studio_editor_ui.rs)::`library_drawer` bornait la largeur entre 290 et 440 points. Le tiroir est peint dans le rectangle du Studio; son contenu s’étire déjà à la largeur disponible.

## Maquette déterministe pré-code

![Maquette de Bibliothèque à la moitié de la largeur de la fenêtre](mockup/library-half-width-50-percent.png)

La maquette garde la capture native en fond et redessine seulement le panneau existant à 640 px, soit 50 % de la fenêtre de 1280 px. Les onglets **Compositions / Assets / Rendus**, la recherche, les deux commandes, le rendu sélectionné, ses détails et ses trois actions correspondent à la capture et au code actuels. Aucun contrôle ni contenu nouveau n’est proposé. Le script reproductible est [`render-mockup.ps1`](mockup/render-mockup.ps1).

## Spécification d’implémentation

- Calculer la largeur à chaque frame comme `studio_bounds.width() * 0.5`; le tiroir suit ainsi la largeur réellement disponible dans le Studio au lieu d’une largeur fixe ou de la résolution du moniteur.
- Garder les marges et le positionnement actuels de 8 px en haut/bas et 18 px à droite.
- Garder les libellés, onglets, recherche, actions, sélection et données inchangés. Le code de contenu existant occupe la largeur disponible et le défilement vertical reste actif.
- Repères à 96 DPI : 640 px sur une fenêtre de 1280 px et 960 px sur une fenêtre maximisée de 1920 px.
- Aucun mouvement ni changement de comportement d’ouverture/fermeture n’est demandé.

## Résultat post-build et limites de preuve

`editing_studio_editor_ui.rs::library_drawer` calcule maintenant `studio_bounds.width() * 0.5` à chaque frame. Le tiroir garde ses marges de 8 px en haut et en bas et de 18 px à droite; son contenu et les interactions du scrim partagé (`studio_backdrop` et `backdrop_response.clicked()`) restent en place.

Un unique `cargo build --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi avant la tentative de capture. Le binaire debug compilé porte le SHA-256 `596713EF4CA5EBD353111782A0F531B68F50A3E2A6962183EAA2D42F372D11DE`. Aucun autre build ni test n’a été exécuté.

La capture écran directe a visé le HWND visible du processus de test (**PID 51700**, classe `Window Class`, titre **Track Content Desktop**), et non le HWND de notification Winit. Le rectangle physique observé était `(78, 78)–(1358, 898)`, soit **1280 × 820 px**. Malgré le premier plan déclaré par Windows, les pixels capturés montraient Codex, GOM Player et Google, pas le rendu du Desktop; cette image invalide a été supprimée. Le DPI de cette fenêtre, son viewport client en points logiques et son échelle effective n’ont pas été établis. Il n’y a donc aucune preuve post-build permettant d’affirmer le ratio rendu dans l’interface, et aucune conclusion n’est étendue à un autre DPI ou écran.

Le binaire déjà installé porte un SHA-256 différent (`66F391B329A6CEBE6296A015529D1662FB429D9305031C19A461D3C5AD1D2A93`); il n’a pas servi de preuve. Le test a été fermé normalement. L’exécutable original vérifié (`3C3EA66BAB7AD03B591EB1FB43CBBAA16065E21C641993DB2D7396CA2FAF9082`) a été relancé et laissé ouvert sous le PID **16872**. Son contrôle `agent-control status` répond, mais rapporte **Une minute pour commencer**, vue **Frame** et dock **Navigateur**, alors que la capture de référence montre **60 secondes pour commencer v6 final**, **Lecteur vidéo** et **Rendus**. La fenêtre est donc relancée; la restauration visuelle de l’état exact n’est pas confirmée. Un essai `PrintWindow` sur son HWND visible est noir et a été supprimé.

Le dossier `evidence/` conserve seulement la capture de référence avant modification; la maquette déterministe reste dans `mockup/`. Ces deux éléments documentent le point de départ et la proposition, pas le résultat rendu. Les états du projet et du registre n’ont pas été volontairement modifiés. Le clic réel du scrim reste non vérifié dans cette session.
