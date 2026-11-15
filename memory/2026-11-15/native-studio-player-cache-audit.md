# Audit correctif du lecteur natif et du cache motion — 15 novembre 2026

## Portée

Relecture indépendante du remplacement WebView2 par le lecteur Rust/egui, de son mixage CPAL, des décodeurs FFmpeg asynchrones et du cache HyperFrames/Pixi. Les vérifications portent sur le code source et ses tests; elles ne qualifient pas le son ou les pixels d’un montage réel.

## Défauts corrigés

- Les commandes `play`, `pause` et `stop` sont maintenant prises en compte par le lecteur. Les commandes `mute`, `volume`, `actual` et `fit` atteignent le moteur. Une commande réveille egui; la pause conserve le timecode exact.
- Le playhead ne démarre pas pendant le décodage du premier plan audio. Les enveloppes de gain sont évaluées avec les timecodes globaux enregistrés par l’inspecteur.
- Un seek en pause redemande un rendu toutes les 16 ms pendant le chargement. Les erreurs terminales FFmpeg, y compris après le repli logiciel, sont visibles dans l’état du lecteur.
- Les textures sont libérées avec leurs décodeurs; le nombre de décodeurs vidéo en parallèle est borné à huit. L’aperçu trie textes et textures par rang de piste et applique le solo aux couches natives.
- Le cache motion accepte le solo, y compris le chemin QuizClip. Un changement de montage ou de média annule l’ancien worker et envoie le protocole d’annulation au runner; un processus qui ne s’arrête pas est tué après dix secondes.
- La clé du cache inclut maintenant `hyperframes-native-runner.mjs`, et les métadonnées taille/date de modification des assets sont recontrôlées au plus une fois par seconde. Un changement normal de fichier invalide ainsi le cache sans lire les gros rushes sur le thread UI.

## Preuves exécutées

- `cargo check --locked` — terminé avec code 0; avertissements `dead_code` existants dans des écrans non reliés au lecteur.
- Tests Rust ciblés — 7/7 tests du moteur de lecture, audio et vidéo, puis 1/1 test de routage des commandes du lecteur.
- Tests Node ciblés (`studio-composition-render` et `studio-player`) — 35 réussis, 0 échoué, 2 ignorés.
- `node --check` sur les runners Pixi et HyperFrames — code 0.
- `git diff --check` — code 0; seuls avertissements de normalisation LF/CRLF sous Windows.

Les deux tests Node ignorés exigent `native/track-content-desktop/runtime/ffmpeg.exe`, absent de cette copie du dépôt. Les contrôles passés démontrent la compilation, les contrats ciblés et l’absence d’erreur de diff; ils ne démontrent pas un rendu complet ni la fluidité sur GPU.

## Limites restantes

- Aucun build de paquet, capture du Desktop lancé, rendu de composition réelle ou écoute audio sur périphérique WASAPI n’a été réalisé pendant cet audit. D3D11VA, la synchronisation A/V réelle, 60 FPS et le budget CPU sur UHD 620 restent à mesurer.
- Le cache est un MP4 H.264 de la composition complète, sans transparence; quand il est prêt, il remplace l’aperçu multicouche. Ce n’est pas encore un clip transparent intégré à la timeline.
- L’invalidation externe des assets utilise leurs métadonnées fichier et le hash déclaré du manifeste. Un contenu modifié tout en conservant exactement sa taille et son horodatage peut encore garder une ancienne entrée de cache; le runner revérifie les hashes des sources lorsqu’il doit rendre une nouvelle entrée.
- Le rendu natif des TextClip est ordonné par piste, mais la capture PNG de commentaire ne compose toujours pas un montage contenant uniquement du texte. L’aperçu Pixi/WebGL 2/WebCodecs et la parité d’une composition HyperFrames réelle restent à qualifier visuellement.

Conclusion : les défauts de code identifiés et reproductibles ont été corrigés et les tests disponibles passent. Le lecteur demeure une intégration vérifiée au niveau du code, pas une qualification de performance ou de parité audiovisuelle.
