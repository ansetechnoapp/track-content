# Lecteur Studio figé sur une image — cycle des textures Pixi

## Symptôme

Le 12 novembre 2026, la capture du montage Chevaline montre `TypeError: Cannot read properties of null (reading 'texture')` alors que le curseur et le temps avancent. Le 13 novembre, après ajout d’un garde de validité, la capture affiche `L’image du clip 84e9d68d-41d1-4b04-9058-00b5a95a6c52 n’a pas fourni de texture utilisable` à 00:58.289. L’utilisateur rapporte que l’aperçu reste sur une seule image pendant toute la lecture. Le montage dure 15:42.969 et comporte 65 clips image.

Le bandeau « Le rendu n’a pas démarré » vient d’une validation séparée de la durée d’export, plafonnée à 10 minutes. Le lecteur de `player.html` appelle `renderer.preview` sans cette validation; cette limite n’explique pas le gel de l’aperçu.

## Diagnostic et limites

Le clip de 00:58.289 correspond à l’asset `pixabay-vallee-5995923.jpg`. Le JPEG existe, fait 210 441 octets et son SHA-256 correspond au reçu du projet (`1474283f…fd9bc2a`). Le chemin média natif renvoie une URL `http://127.0.0.1:<port>/media/<UUID>` sans suffixe de fichier, même si sa réponse HTTP porte le type `image/jpeg`.

La cause exacte de l’erreur de la nouvelle capture est la sélection du parseur Pixi. Dans Pixi 8.19, `loadTextures.test()` accepte une extension d’image connue ou un data URL MIME; il ne choisit pas le parseur à partir du `Content-Type` d’une URL HTTP opaque. Sans parseur, `Loader._getLoadPromiseAndParser()` renvoie `null`. Le garde du renderer a donc correctement signalé une absence de texture, mais le premier correctif avait traité une course de cycle de vie qui n’était pas la cause de ce cas.

Un défaut connexe maintenait la promesse rejetée dans `imageSprites`, empêchant tout nouvel essai tant que le clip restait actif. Une référence hors portée dans `applyClipEffects` (`composition` et `PIXI`) pouvait aussi faire échouer des clips avec effets; ce défaut était séparé du problème d’image.

## Correction

La correction du 13 novembre couvre l’ensemble du contrat image du Studio. `image_media_format` centralise dans `media_server.rs` l’extension, le type MIME et le codec FFprobe; le sélecteur de fichiers, l’import et le serveur réutilisent cette table. Les formats admis sont `.jpg`, `.jpeg`, `.png` et `.webp`. AVIF, SVG, GIF, BMP et TIFF ne sont pas admis par l’import actuel.

Les URL publiées deviennent `/media/<UUID>.<extension réelle en minuscules>`. La route vérifie que le suffixe correspond au fichier enregistré, mais conserve la recherche sur le jeton UUID; une URL sans suffixe reste acceptée pour compatibilité. `player.rs` retire le suffixe avant d’élaguer les médias, sinon le cache chercherait `UUID.jpg` alors que le registre indexe `UUID`.

`composition-renderer.js` remet l’URL suffixée à `PIXI.Assets.load(url)`, qui sélectionne automatiquement son parseur. Le test du lecteur couvre les quatre extensions et simule le rejet d’une URL opaque sans extension. À l’échec, le renderer retire le record rejeté puis sérialise le nettoyage du cache avant un nouvel essai; les files par URL et le compteur de releases protègent aussi des unload concurrents. `applyClipEffects` reçoit l’instance Pixi et la composition courantes.

`media_server.rs` sert les scripts du lecteur avec `Cache-Control: no-cache` plutôt qu’une URL immuable sans version, afin qu’une WebView2 persistante revalide le renderer après une mise à jour.

Aucune donnée du projet, aucun média et aucun registre d’identité n’ont été modifiés.

## Vérification

`node --check` et les 35 tests de `tools/studio-composition-render.test.mjs` réussissent, y compris le chargement des quatre extensions et le nouvel essai après échec. Le filtre Rust `cargo test ... image -- --quiet` passe 8 tests; le test du serveur vérifie URL, MIME, compatibilité sans suffixe et rejet d’un suffixe incohérent. `cargo fmt --check`, `git diff --check` et le build debug corrigé passent. Une exécution Rust plus large a trois échecs dans des tests de glisser-déposer, catalogue des skills et proposition périmée, sans rapport avec le lecteur. `agent-control status` ne trouve aucune session; la fenêtre native et la lecture complète WebView2 restent donc à vérifier après redémarrage.
