# Preuves post-build — Système créatif Texte & audio

Captures diagnostiques produites le 2 novembre 2026 depuis l’arbre de travail. Le binaire `gui-diagnostics` a le SHA-256 `4B08F9C75FC8BC05AD1ED17AFE4274DE6DF5F2343A22F053AEB620BBAA027988`.

| Format | Surface | Image | Dimensions egui |
|---|---|---|---:|
| Grand écran | `editing-studio-text-audio` | [Capture large](wide-1920x1028/editing-studio-text-audio.png) | 1920 × 1028 |
| Compact | `editing-studio-text-audio-compact` | [Capture compacte](compact-980x780/editing-studio-text-audio-compact.png) | 980 × 780 |

Les manifestes `snapshots.json` conservent les SHA-256 des images et les limites du diagnostic. La fixture contient un lot A/B/C synthétique dont les états sont en attente, en cours et en échec; aucun MP4 de proposition n’est terminé, donc **Comparer** reste désactivé. Le preview central est vide dans cette fixture.

`fixtureRevisionUnchanged: true` et `agentPlansOrHumanDecisionsCreated: false`. Les manifestes indiquent aussi `actionParityTested: false` et `releasePackageTested: false`. Ces images vérifient la disposition egui; elles ne valident pas une lecture vidéo/audio réelle, les pixels CEF/WebView2, les gestes souris ni le build Release.
