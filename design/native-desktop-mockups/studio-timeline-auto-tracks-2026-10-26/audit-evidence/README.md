# Preuve native de l’audit timeline — 26 octobre 2026

## Build et contrôles

Le binaire utilisé pour la capture est `native/track-content-desktop/target/debug/track-content-desktop.exe`, reconstruit depuis les sources courantes avec :

```powershell
cargo build --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
```

Le build a réussi. Le glissement vidéo entre pistes a ensuite été effectué dans cette fenêtre native, avec trois positions intermédiaires du pointeur avant le relâchement.

## Résultats observés

- Avant l’essai, la vidéo est sur **Calque 1** de `0 à 20 s` et le texte sur **Calque 2** de `2 à 5 s` : [capture avant le glissement](native-build-before-drag-r37.png), SHA-256 `44E2A29ED9466947363D715358A3624D5CAFD0E6E954F4C5E459ACA3DD384CEC`.
- Après trois déplacements du pointeur et le relâchement, la même vidéo est sur **Calque 3** de `12 à 32 s`. La distance totale est conservée malgré les événements intermédiaires : [capture après glissement multi-étapes](native-build-after-multistep-drag-r38.png), SHA-256 `C8F5D6AF0AC8BB548C83A879913320D4057CEC86E2983A21E481DD4B77C03663`.
- Après `Ctrl+Z`, la vidéo revient sur **Calque 1** et l’état de timeline est `dirty=false` : [capture après annulation](native-build-after-undo-r39.png), SHA-256 `2B8DEF29DFC051A49873309C4460252D26F8E2C7D895F92C6D633329D327CA45`.
- Un texte a ensuite été déplacé sur la piste vidéo. La capture montre **VIDÉO** et **TEXTE** sur la même rangée **Calque 1** : [capture vidéo + texte sur une piste](native-build-video-text-same-track-r40.png), SHA-256 `F796463918D9598E3D8500897D6091511FCA4FFCF6F69E71C8CC9337A443DE41`. L’annulation suivante a laissé la timeline propre (`revision=41`, `dirty=false`).

Les captures prouvent le comportement natif vidéo/texte. Image et audio passent également par le dépôt sur une piste générique dans le code; ces deux types n’ont pas été manipulés pendant cette session live.

## Limite de l’aperçu

Le panneau d’aperçu affichait une erreur de décodage vidéo parce que le profil WebView/CEF était déjà utilisé par une autre fenêtre Track Content. Cela n’a pas empêché les gestes natifs de timeline; le décodage et le rendu de la vidéo ne sont pas validés par ces captures.

## Requalification sur le build corrigé — 27 octobre 2026

Le binaire final `native/track-content-desktop/target/debug/track-content-desktop.exe` a été reconstruit après les corrections des cas limites. Son SHA-256 est `EDEEA1E71E2D217687C2CE132C7C1C172E881B9397EF80BBB005605CC76B7EF5`. Les vérifications sont passées : 23 tests Rust ciblés, 5 tests du runner/rendu JavaScript et le build natif. Le build garde des avertissements Rust existants hors de ce lot.

- Avant le geste, le build final affiche la vidéo sur **Calque 1** et le texte sur **Calque 2** : [capture native r46](native-build-final-before-r46-2026-10-27.png), SHA-256 `2B157FD2EF5F40AC236ED4F217AE5C74BBBB9F145752D2498745A874146B3DDB`.
- Le texte a été glissé verticalement par plusieurs événements natifs de pointeur et relâché sur **Calque 1**. La capture r47 montre **VIDÉO** et **TEXTE** sur la même rangée : [preuve du mélange sur une piste](native-build-final-mixed-lane-r47-2026-10-27.png), SHA-256 `976FB666709CD3B0651828C3D013C45AC2A22CFBEC58919D6068EEDF03FF837D`. L’état de session après le geste était `revision=46`, `dirty=false`.
- `Ctrl+Z` remet le texte sur **Calque 2** : [capture après annulation r48](native-build-final-after-undo-r48-2026-10-27.png), SHA-256 `BDF4FFD0B1AA5116007751A20331E82D295E9CB13425616C0D15EF28C9842EA2`. L’état final de session est `revision=47`, `dirty=false`.

Les captures r46–r48 viennent de la même fenêtre native sur le binaire final, composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, à 1280 × 820 points. L’application est laissée sur **Timeline**, panneau latéral fermé, sans modification non enregistrée ni worker actif. L’aperçu vidéo reste noir dans cette session : les captures prouvent le glisser-déposé vidéo/texte et son annulation, pas le décodage média. Les images et l’audio passent par le code de dépôt générique, mais n’ont pas fait l’objet d’un geste live ici.

Les tests de régression couvrent aussi : transfert vers une piste vidéo complètement occupée (le clip garde sa piste source), groupe lié avec chevauchement vidéo sur la piste cible (le groupe ne bouge pas), piste cible obsolète (contrôle des collisions de la piste source) et rognage audio/vidéo d’au moins une image.
