# Preuve live du partage de passages — 29 octobre 2026

Ces captures viennent d’une fenêtre native Track Content Desktop réellement ouverte sur **Expérience avec une bouteille Mirinda**. Elles sont issues du framebuffer egui du build final; elles ne proviennent ni d’une maquette ni du harnais `--gui-snapshot`.

## Origine vérifiable

- Exécutable lancé sans argument de diagnostic : `native/track-content-desktop/target/debug/track-content-desktop.exe`.
- SHA-256 de l’exécutable : `6E213FE6D24B67F14B35449A70DAEAA2D5124F6A7FA0BF53426689E06810F193`.
- Session Desktop : `f25aa15b-650f-4383-8011-7e61ca127372` (PID `32080`).
- Projet : `Expérience avec une bouteille Mirinda` — `projet-777d310e-93ff-4e7c-b546-838c5ce79553`.
- Composition : `cf1e439b-6c9c-4f64-81d3-66bff70a1419`.
- Chaque capture a été demandée depuis cette fenêtre avec `agent-control.mjs snapshot`; le reçu indique `scope=egui_framebuffer`, `1280 × 820`, et l’empreinte enregistrée ci-dessous.
- Chaque PNG du dossier est une copie octet pour octet du fichier capturé par Desktop; ses SHA-256 a été comparé au fichier source.

## Captures

| État visible | Capture | SHA-256 du PNG |
|---|---|---|
| Avant sélection : action désactivée, timeline Mirinda réelle | [actual-native-before.png](actual-native-before.png) | `B20E5AD521DB68E8ACBD091CA9A0CE9483EDC69F23F00B8BCB96EB0059DC5207` |
| Deux plages A et B sur toutes les pistes | [actual-native-selection-a-b.png](actual-native-selection-a-b.png) | `0213AEFED6940D40CEB486150A20BE9EDD4B4CCC6FBF117FBE9DC06EF36019A1` |
| Défilement de la bande vers B et le clip entier C | [actual-native-selection-b-c.png](actual-native-selection-b-c.png) | `7EBEA33F79B9C30977960DD62A2F58C7B124FDCE3ED15C69B700E501AF0BE544` |

## État live constaté

- A : `10 033 333 → 19 600 000 µs` (30 i/s, toutes les pistes).
- B : `36 833 333 → 47 966 667 µs` (30 i/s, toutes les pistes).
- C : clip vidéo entier `ae9a69c1-e4cb-448c-b441-e6a0e3ea06bd`.
- `timeline_share_selection.snapshot` expose bien A, B et C dans le projet et la composition ci-dessus.
- Les gestes n’ont pas édité le montage : révision `61`, `edit_revision=0`, `dirty=false`, `selected_clip_id=null`, curseur de lecture inchangé à `0`.
- Le bouton de partage n’a pas été activé. Aucun dossier d’export n’a été créé et le presse-papiers n’a pas été remplacé.

La capture représente uniquement l’interface native egui. Le contenu des fenêtres enfants CEF/WebView2 n’est pas inclus et ne sert pas de preuve pour cette fonction.
