---
name: studio-montage-depannage
description: "Diagnostique vite une panne du Studio pendant un montage : écran qui ne montre pas une écriture CLI, vue lente avec appels en boucle, erreur « duplicate column name », rendu Motion Craft refusé. Utiliser quand : le résultat à l'écran ne correspond pas à ce que l'agent vient d'écrire, ou le Studio se comporte anormalement."
metadata:
  source: track-content-repo
---

# Dépannage du Studio pendant un montage

Règle de départ : **la base fait foi, pas l'écran.** Vérifier l'état enregistré avant de réécrire quoi que ce soit, sinon on risque des clips en double ou un conflit de révision.

```text
track-content-desktop --compact editing-studio timeline list <PROJECT_ID>
```

La réponse donne pour chaque chronologie son `name`, son `composition_id` et sa `revision`.

## L'écran ne montre pas mon écriture CLI

1. Lancer la commande ci-dessus. Si l'écriture n'y est pas, elle a échoué : lire l'erreur renvoyée par la CLI.
2. Si l'écriture y est et porte sur **une autre chronologie** que celle affichée : c'est voulu quand le suivi de l'agent est coupé. La lecture ou un clic sur la règle met le suivi en pause. Ne pas réécrire ; demander à l'utilisateur de réactiver le bouton de suivi ou de cliquer sur l'onglet.
3. Si l'écriture y est, sur la chronologie affichée, mais que l'écran montre l'ancien état : la fenêtre tourne sur une version antérieure au correctif du 24 décembre 2026. La rouvrir (elle relit la base) et vérifier la version (voir « Version » plus bas).

## Vue Montage ou Texte/Audio lente, mêmes appels en boucle

Signe : au repos, la même méthode part des dizaines de fois en quelques secondes (`studio.media.proxies.status`, `studio.text_audio.state`).

Vérifier, sans toucher aux données réelles (profil temporaire) :

```text
node --test --test-name-pattern=repos native/track-content-desktop/tests/ui-v2-studio.e2e.mjs
```

Deux causes déjà rencontrées, à chercher en premier si la boucle revient :

- **Interface :** un `$effect` Svelte appelle une méthode qui lit puis réécrit le même état. Ne suivre que les identifiants utiles et appeler la méthode sous `untrack`.
- **Pont Rust :** une lecture renvoie `composition`, le pont la diffuse comme une modification (`src/ui_bridge/handlers.rs`) et la vue relit. Seules les méthodes `*.state` sont exclues : toute nouvelle lecture renvoyant `composition` doit suivre ce nom.

## `duplicate column name: <colonne>`

Deux ouvertures simultanées ont ajouté la même colonne. Relancer la commande une fois : la colonne existe désormais. **Ne pas supprimer la base.** Si l'erreur revient sur une version à jour, la migration en cause n'utilise pas `crate::storage::add_column` : la corriger ainsi.

## Rendu Motion Craft refusé

| Message | Cause et action |
|---|---|
| `fps doit valoir 24, 30 ou 60` | Corriger `fps` dans la demande. |
| `durationSec doit être compris entre 0.8 et 20.0` | Découper ou raccourcir la scène. |
| `CDP timeout on …` ou port CDP non atteint | Le navigateur sans fenêtre n'a pas répondu. Observé quand `USERPROFILE`, `APPDATA` ou `LOCALAPPDATA` sont redirigés : ne pas les redéfinir, puis relancer. |

## Version

Les correctifs d'interface sont dans `frontend/desktop-ui/dist`, les correctifs Rust exigent un exécutable reconstruit après le commit `fix(studio)` du 24 décembre 2026. Un exécutable `release` plus ancien ne les a pas.

## Vérifier le Studio après une correction

```text
pnpm run desktop:e2e
```

Il faut l'exécutable debug construit et `ffmpeg` dans le PATH. La suite travaille dans des profils temporaires et ouvre un Edge sans fenêtre : elle ne lit ni la base réelle ni la session ouverte. Faits et preuves : [compte rendu du 24 décembre 2026](../../../memory/2026-12-24/studio-montage-bugs-e2e.md).
