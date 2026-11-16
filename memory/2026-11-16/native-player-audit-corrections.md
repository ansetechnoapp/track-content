# Audit et corrections du lecteur natif HyperFrames — 16 novembre 2026

## Portée

Audit du lecteur natif de Montage vidéo, de ses fenêtres audio, du cache HyperFrames et des contrôles compacts. Deux revues indépendantes ont couvert l’audio et le couple cache/UI. Le projet de recette était Chevaline, composition `de77dfcf-61b8-49c2-9d62-4d0d590c64fd`, durée `15:42.969`.

## Défauts trouvés et corrections

### Audio en fenêtres

- La fenêtre de décodage couvre maintenant 5 s avant et 30 s après le curseur; les échantillons sont chargés par segments de 10 s. Le début est borné à zéro.
- Le cache et chaque plan audio ont chacun une limite de 64 Mio. Le budget d’un plan compte les segments uniques conservés par `Arc`, ce qui ferme la fuite de borne qui subsistait quand un cache évincé restait référencé par un plan actif.
- Un plan qui dépasse son budget retourne une erreur explicite. Il n’agrandit pas silencieusement la mémoire; un projet avec beaucoup de pistes audio simultanées peut donc demander de réduire les sources actives.
- Les conversions FFmpeg périmées sont annulées et leur processus est terminé lors d’un seek hors fenêtre, d’un changement de signature ou de l’arrêt du moteur. La signature audio de revue comprend maintenant l’identifiant et le SHA-256 de la version.

### Cache HyperFrames

- Un reçu absent, invalide ou trop volumineux est traité comme un cache à régénérer plutôt que comme une erreur bloquante.
- La préparation de la clé et le hachage des sources passent dans le worker; le montage reste utilisable pendant ce travail.
- Le verrou du renderer porte un jeton propriétaire, est renouvelé toutes les 15 s et n’est supprimé que par son propriétaire. Cela évite qu’un rendu dépassant une heure soit pris pour un verrou abandonné.
- Le contrat courant de composition réserve la transparence au WebM VP9 avec alpha. Ce chemin garde le décodeur logiciel afin de conserver l’alpha; le MP4 H.264 du cache correspond à la sortie opaque. La recette ne prouve pas la liaison d’un MP4 transparent.

### Aperçu compact et erreur

- Le sélecteur de format affiche les valeurs `16:9` / `9:16`, et celui du cadrage la valeur `Remplir` sans préfixes `Format` ou `Vidéo`.
- Le titre devient `Aperçu` en panneau compact et reste `Aperçu du montage` en panneau large.
- La hauteur du canvas est calculée sans réserver une rangée à l’erreur du lecteur. Les états de chargement et d’erreur sont dessinés en overlay dans le cadre vidéo; aucun état d’erreur n’était présent dans la capture de recette, donc l’overlay n’est confirmé que par le code.

## Preuves de validation

- `cargo test --locked --offline --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop-agent-update editing_studio::native_playback -- --test-threads=1` : **16 réussis, 0 échec** (audio, horloge, moteur, cache motion et vidéo).
- `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` : build réussi. Bundle `1ad8c616cfb9453bc69b5024ff5bbe5dccfb74326ff9b00e47d8ac0baf5c649c`; SHA-256 de l’exécutable `96c700321b5c6194c6586a4acf0b22693845694b6723663087bdc780f01fb7cb`.
- `git diff --check` : exit 0; seuls avertissements de normalisation LF/CRLF Windows.
- Recette live sur Chevaline : le playhead a été déplacé à `5:09.200`, `10:00.467` et `15:01.967`; la capture finale à `15:06.316` montre une image rendue proche de la fin. L’état final de la timeline reste `dirty: false`; le panneau Browser a été remis visible.
- Capture large, fenêtre native `1280 × 820` : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\8a2ac71a04502965bec70d5b070e4710e369c06f3650f285ba1c3b223a02c55d.png` (SHA-256 `5a0a24db84f2dc274aca44e2463fddf17aee4d1c9ee2e540cefbfd8cbb4818c1`). Elle montre le cadre rendu à `15:06.316`, la durée totale, ainsi que les sélecteurs compacts. Une capture du panneau central étroit montre le titre `Aperçu` : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\82c09e4d47b95bb4e5a47f001d6c1c4ff83804709cabe772ec040f8f7a0a6614.png`.

## Limites de la preuve

Le `60 i/s` visible dans l’inspecteur est la cadence déclarée de la composition; l’application n’expose pas de compteur de frames présentées/perdues et cette recette n’est donc pas une mesure de débit réel à 60 FPS. Les seeks et l’image rendue sont observés en direct. La mémoire du processus n’a pas été profilée; les 64 Mio sont des limites logiques du cache et d’un plan, pas une mesure du pic RAM total. La transparence WebM est couverte par un test de sélection du décodeur, pas par un rendu HyperFrames transparent exécuté pendant cette recette.
