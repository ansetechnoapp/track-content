# Manifeste CEF périmé en mode Debug

## Contexte

Le 19 octobre 2026, l’interface Desktop affichait une erreur au lancement du Navigateur intégré, en pointant vers `native/track-content-desktop/target/debug/runtime/cef/154.0.34/runtime.json`.

## Symptôme observé

La capture montre « Runtime CEF incompatible » et le chemin du runtime voisin du binaire Debug. Le manifeste source `native/track-content-desktop/runtime/cef/154.0.34/runtime.json` est au schéma 2 / protocole 3, tandis que la copie `target/debug` était au schéma 1 et ne déclarait aucun protocole.

## Cause confirmée

`runtime_identity()` examinait d’abord le runtime adjacent à `track-content-desktop.exe`. Dès qu’il y trouvait `track-content-browser.exe`, il validait cette copie et retournait son erreur sans considérer le runtime source, pourtant actuel. La compilation de `browser-runtime/build.mjs` publie dans `runtime/cef/154.0.34`; elle ne met pas à jour la copie ignorée sous `target/debug`.

## Résolution

La recherche du binaire Debug examine maintenant d’abord le runtime source du dépôt, puis les chemins adjacents habituels. L’ordre Release reste inchangé. Le code n’altère aucun fichier runtime généré.

## Validation

`cargo check --locked --offline --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` et `cargo build --locked --offline --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussissent. `git diff --check` ciblé réussit. Aucun test ni essai de fenêtre n’a été exécuté; le binaire est reconstruit, et l’application doit être ouverte ou relancée pour observer le correctif dans l’interface.

## Limites

L’avertissement du registre projet était distinct du runtime CEF; le registre est maintenant synchronisé comme décrit dans [le rapport du gestionnaire de projets](project-manager-errors.md). Aucun essai de fenêtre n’a été fait.
