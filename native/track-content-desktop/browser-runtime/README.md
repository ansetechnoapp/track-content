# Composant navigateur Windows

CEF 154.0.34 / Chromium 154.0.8037.98, Windows x64, bindings Rust publics `cef` 154.5.0. L’atelier reste en Rust/egui; les Outils web locaux gardent WebView2. Sites utilise un BrowserView Chrome style créé avec `WindowInfo::set_as_child` dans la fenêtre native.

## Construire

Depuis le dépôt existant :

```powershell
node native/track-content-desktop/browser-runtime/build.mjs
```

Le constructeur vérifie le SDK public, puis prend le bail partagé Cargo (4 096 Mio, deux threads). MSVC, CMake et Ninja des Visual Studio Build Tools sont requis. Le cache généré `.tmp/cef` évite la limite de longueur de chemin MSVC; ce n’est pas une copie du dépôt. Le SDK déjà téléchargé sous `runtime/cef/build` peut être réutilisé.

La sortie est `../runtime/cef/154.0.34` : bootstrap CEF renommé `track-content-browser.exe`, DLL applicative du même nom, bibliothèques Chromium, locales et `runtime.json` avec versions et empreintes. Le constructeur ne ferme aucune application pour remplacer un fichier chargé. L’assembleur Windows recopie uniquement cette version du runtime, sans les caches de compilation. La signature et la distribution restent à qualifier.

## Responsabilités

- `host.rs` : initialisation et boucle CEF, création du BrowserView enfant, navigation, dimensions en DIPs, visibilité, fenêtres popup et fermeture.
- `placement.rs` : validation du HWND enfant et conversion DIP/pixels; position et taille appliquées ensemble sur le thread UI CEF. Le shell ne repositionne plus cette fenêtre en parallèle.
- `ipc.rs` : liaison loopback privée authentifiée par jeton aléatoire; commandes conservées jusqu’à l’initialisation CEF.
- `protocol.rs` : contrat JSON borné partagé avec le module natif `sites/flow_browser/embed.rs`.
- `lib.rs` : export `RunWinMain` appelé par le bootstrap officiel, qui fournit le sandbox.

Le composant a un profil persistant propre. Le mode de connexion manuelle ne publie pas CDP. « Activer les médias » ferme normalement puis rouvre le même profil avec CDP loopback pour la sélection et l’import natifs. Les popups conservent leur relation JavaScript avec la page d’origine et restent dans le panneau.

Les champs éditables, le focus, l’IME et les commandes de presse-papiers passent par le BrowserView natif de CEF; aucun script ne simule la frappe ou ne remplace le presse-papiers. Le fonctionnement doit être confirmé dans la fenêtre. Aucun transfert de cookies depuis Chrome/Codex, aucun changement de User-Agent, aucun contournement du sandbox et aucun rattachement `SetParent` d’une fenêtre Chrome existante.

Le Chrome runtime CEF expose un sous-ensemble de capacités d’extensions et la page `chrome://extensions` est routée dans la vue intégrée. Les extensions ne sont pas toutes compatibles avec CEF et leur installation, leurs API et l’ouverture effective de cette page restent à qualifier. Les extensions V8 CEF (`CefRegisterExtension`) constituent une API distincte; leur prise en charge est dépréciée dans M154.

## Qualification

La compilation ne valide ni la connexion Google, ni les extensions, ni la saisie/copie dans la fenêtre réelle. Google peut refuser CEF : [aide officielle](https://support.google.com/accounts/answer/7675428?hl=en-US). L’état CLI distingue la présence des fichiers du runtime, la création d’un HWND enfant et les usages réellement vérifiés.

Architecture, captures et limites : [Sites et médias](../docs/sites-integration.md), [maquette et comparaison](../../../design/native-desktop-mockups/sites-browser-2026-10-09/README.md).
