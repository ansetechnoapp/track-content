# Lecteur Studio figé sur une image — cycle des textures Pixi

## Symptôme

Le 12 novembre 2026, la capture du montage Chevaline montre `TypeError: Cannot read properties of null (reading 'texture')` alors que le curseur et le temps avancent. L’utilisateur rapporte que l’aperçu est resté sur une seule image pendant toute la lecture. Le montage canonique dure 15:42.969 et comporte 65 clips image; le cadre devrait donc changer au fil de la lecture.

Le bandeau « Le rendu n’a pas démarré » vient d’une validation séparée de la durée d’export, plafonnée à 10 minutes. Le lecteur de `player.html` appelle `renderer.preview` sans cette validation; cette limite n’explique pas le gel de l’aperçu.

## Diagnostic et limites

`renderPreviewRequest` intercepte les erreurs du renderer et les transmet à l’interface. Si `app.renderer.render(stage)` échoue, le canvas peut garder sa dernière image peinte alors que le curseur et l’audio continuent. La capture ne contient pas de pile CEF, donc elle ne permet pas d’attribuer le TypeError à une ligne précise. L’audit a aussi trouvé une référence hors portée dans `applyClipEffects` (`composition` et `PIXI`) qui pouvait faire échouer les clips munis d’effets; ce défaut est distinct du TypeError montré.

Le renderer charge les images avec `PIXI.Assets.load` et décharge les images inactives avec `PIXI.Assets.unload`. Dans Pixi 8.19, les opérations de déchargement et le cache de promesses du loader peuvent se chevaucher avec un nouveau chargement de la même URL; le loader peut alors remettre une texture que le déchargement va détruire. Cette course est démontrable dans les sources locales et peut invalider un Sprite. Le garde existant évitait déjà plusieurs transitions adjacentes, mais pas un nouveau chargement arrivé pendant un déchargement lancé. C’est une cause possible du gel observé, pas une preuve de l’appel exact dans cette capture.

## Correction

`composition-renderer.js` sérialise `Assets.load` et `Assets.unload` dans une file par URL absolue normalisée. Les nettoyages regroupent les clips de même URL; un compteur de releases en attente empêche un ancien cleanup de décharger une texture encore utilisée par un sprite déjà retiré de la map. Un load qui arrive pendant un unload déjà démarré attend sa fin et recharge ensuite. Le renderer signale explicitement une texture absente ou détruite. `applyClipEffects` reçoit maintenant l’instance Pixi et la composition courantes.

`media_server.rs` sert les scripts du lecteur avec `Cache-Control: no-cache` plutôt qu’une URL immuable sans version, afin qu’une WebView2 persistante revalide le renderer après une mise à jour.

Aucune donnée du projet, aucun média et aucun registre d’identité n’ont été modifiés.

## Vérification

`node --check native/track-content-desktop/src/editing_studio/composition-renderer.js` et les 35 tests de `tools/studio-composition-render.test.mjs` réussissent. Le test natif `loopback_media_server_serves_the_motion_renderer_route` réussit; `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` compile aussi le binaire debug. L’application déjà ouverte n’a pas été relancée avec ce binaire et la lecture du montage n’a pas été rejouée; le correctif reste à qualifier dans la vraie WebView2.
