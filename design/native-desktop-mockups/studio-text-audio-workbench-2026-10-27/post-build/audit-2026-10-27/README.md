# Audit final — Atelier Texte & audio — 27 octobre 2026

## Résultat

L’audit a couvert le code métier, le renderer PixiJS, les opérations CLI, l’interface native et ses états large/compact. Les défauts confirmés ci-dessous sont corrigés. Le build de diagnostic final est le paquet `aa6d47c446f15477e258c0a097ec0017f39c80089a15c71465e8fa18886233c4`, SHA-256 exécutable `cb2d2f333296d2b25b644532abf6de7a3c0bf78a1be1e9d074dca4b758c8b30e`; il embarque le runtime CEF 154.0.34 et n’a pas été activé.

Le build standard `cargo build --locked --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --bin track-content-desktop-agent-update` réussit; le binaire normal a le SHA-256 `D83144258222FD8041E8D9A95FE37FB6341B6011D016061745319056C37312CD`. La suite Rust avec `gui-diagnostics` passe **542 tests, 3 ignorés, 0 échec**; les suites Node du renderer et du navigateur passent **25/25**. `rustfmt --check` ciblé, `node --check` et la vérification de whitespace sur les fichiers touchés passent. Le contrôle global trouve du whitespace final dans des SVG et notes de projet préexistants et sans rapport avec cet atelier; ces fichiers sont restés intacts.

## Défauts corrigés

- La partition rognait ses dernières pistes en hauteur compacte. Le calcul réserve maintenant l’espace du panneau central, réduit les rangées au breakpoint compact et garde les sept rangées visibles à 980 × 680.
- Les diagnostics lançaient l’ancien écran Montage vidéo au lieu de TextAudioWorkshop. La fixture ouvre maintenant le bon onglet, prépare l’identifiant de projet dans son profil temporaire et sélectionne réellement Inspecteur en format compact.
- Le texte placé avant le premier mot minuté disparaissait du rendu tokenisé. Le renderer conserve ponctuation, espaces et retours à la ligne; le test couvre les guillemets français et le texte multiligne.
- Les animations de mot et de groupe démarraient au début du clip même quand les minutages importés arrivaient plus tard. Elles démarrent maintenant à `start_us` du mot ou au premier mot du groupe; les animations de bloc restent relatives au clip.
- L’effacement du texte détruisait la mauvaise référence PixiJS et pouvait interrompre le renderer. Il retire et détruit maintenant le conteneur réellement monté.
- Le panneau audio acceptait un point d’enveloppe après la fin audible du clip. L’interface le borne dans le clip sélectionné et `check` signale les points hors plage.
- Le guide CLI décrivait à tort toutes les clés comme relatives au clip; il précise maintenant les origines distinctes bloc, groupe et mot.

## Preuve visuelle

Ces captures viennent du binaire natif diagnostique exact ci-dessus et d’une fixture synthétique dans un profil Desktop sous TEMP. Le lecteur noir est attendu : cette capture framebuffer egui ne contient pas les pixels enfants WebView2/CEF.

### Vue large — 1280 × 820

Script et passage à gauche, lecteur au centre, quatre sections d’inspecteur à droite, sept pistes en bas.

![Capture native large](ui-workbench-wide-1280x820-final.png)

SHA-256 PNG : `B7294DA974A98E087173514BC91C15224E8E77F31C9285AD71A3BDDBC1BD57E2`.

### Vue compacte — 980 × 680

Inspecteur ouvert seul à côté de l’aperçu; bouton Script accessible pour remplacer le panneau; les sept pistes restent visibles. L’inspecteur défile verticalement pour ses sections inférieures.

![Capture native compacte](ui-workbench-compact-980x680-final.png)

SHA-256 PNG : `775A775F989BC4B95E868A6F8D8A4160822B0B6D899AB1D1D1F72B5F538BC53B`.

## Contrôles métier et limites

Le catalogue CLI expose 15 opérations et 6 recettes. `capabilities`, `show` et `check` ont été vérifiés en lecture seule sur le projet utilisateur `projet-777d310e-93ff-4e7c-b546-838c5ce79553`, composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, révision 54 : document propre, aucune mutation appliquée. Les contrôles automatiques ne marquent pas une revue comme validée.

Un preview CEF antérieur (run `272ab98e-a384-42e0-90fb-e899735ada08`, build standard alors disponible SHA-256 `AE12D126FAF30914E97F97E26F6AFDF81FBDA08523379440072314AFC3A0BE58`) a rendu 180 images sur 6 s, taille 576 × 1024. Le reçu [`render-report.json`](render-report.json) et les images décodées à [2,5 s](render-frame-2_5s.png), [4,2 s](render-frame-4_2s.png) et [5 s](render-frame-5s.png) sont conservés ici. Ce run a exercé CEF Outils web, PixiJS/WebGL 2/WebCodecs VP8 et FFmpeg H.264/AAC. Il précède les corrections finales et la composition ne contient aucun texte de passage, mot minuté ou effet distinct; il qualifie le pipeline vidéo, pas la ponctuation ou le calage des animations corrigés.

Le scénario complet combinant plusieurs groupes, animation mot à mot, cadre ancré et effet synchronisé n’a pas été exercé ensemble sur une composition isolée. L’audit ne le présente donc pas comme qualifié. `check.audio_measurement` reste `null` sans export complet; le preview partiel précédent mesurait `-70 LUFS`, sans true peak exploitable.

À la clôture, aucun processus Desktop ni session de contrôle n’était actif. L’audit n’a pas modifié la composition utilisateur, fermé sa fenêtre par commande ni activé le paquet de diagnostic. Les preuves avant conception, maquettes et historique détaillé restent dans le [dossier de conception](../../README.md).
