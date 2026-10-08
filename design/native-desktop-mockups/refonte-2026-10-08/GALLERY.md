# Galerie — refonte Track Content

> **Galerie initiale archivée — rejetée comme référence d’implémentation.** Les images ci-dessous montrent une exploration visuelle, pas une refonte validée. Elles divergent des états et commandes réels décrits dans [l’audit de comparaison](COMPARISON-AUDIT.md). Ne pas s’en servir pour modifier l’interface; une galerie fidèle doit les remplacer.

Maquettes source en SVG et rendus PNG, tous au format 1440 × 900. Les bandeaux `MAQUETTE` et les zones vides évitent de présenter des projets, mesures ou opérations fictifs comme des données réelles.

## Captures de l’interface actuelle

| Écran | Capture PNG |
|---|---|
| Accueil | [PNG](observations/home-current.png) |
| Nouvelle production | [PNG](observations/production-current.png) |
| Sites et médias | [PNG](observations/sites-current.png) |
| Paroles et transcription | [PNG](observations/speech-current.png) |
| Récupération `/tools` | [PNG](observations/tools-recovery-current.png) |

## Destinations natives et états

| Écran | Maquette PNG | Source SVG |
|---|---|---|
| Accueil agents | [PNG](native/home.png) | [SVG](native/home.svg) |
| Projets | [PNG](native/projects.png) | [SVG](native/projects.svg) |
| Importer les projets | [PNG](native/import.png) | [SVG](native/import.svg) |
| Nouvelle production | [PNG](native/production.png) | [SVG](native/production.svg) |
| Opérations et résultats | [PNG](native/history.png) | [SVG](native/history.svg) |
| Sites et médias | [PNG](native/sites.png) | [SVG](native/sites.svg) |
| Outils web | [PNG](native/tools.png) | [SVG](native/tools.svg) |
| Récupération de la vue /tools | [PNG](native/tools-recovery.png) | [SVG](native/tools-recovery.svg) |
| Terminal | [PNG](native/tools-terminal.png) | [SVG](native/tools-terminal.svg) |
| Paramètres | [PNG](native/settings.png) | [SVG](native/settings.svg) |
| Ressource Stickman | [PNG](native/reference.png) | [SVG](native/reference.svg) |
| Stickman · test mouvement | [PNG](native/stickman-mocap.png) | [SVG](native/stickman-mocap.svg) |
| Stickman · modèle de scène | [PNG](native/stickman-template.png) | [SVG](native/stickman-template.svg) |

## Modules natifs

| Module | Maquette PNG | Source SVG |
|---|---|---|
| Paroles et transcription · `speech` | [PNG](native/module-speech.png) | [SVG](native/module-speech.svg) |
| Capture vidéo source · `captures` | [PNG](native/module-captures.png) | [SVG](native/module-captures.svg) |
| Nettoyage voix off · `voice` | [PNG](native/module-voice.png) | [SVG](native/module-voice.svg) |
| Pipeline audio Audacity · `audio` | [PNG](native/module-audio.png) | [SVG](native/module-audio.svg) |
| Transitions CapCut · `capcut` | [PNG](native/module-capcut.png) | [SVG](native/module-capcut.svg) |
| Convertir les légendes CapCut · `reuse` | [PNG](native/module-reuse.png) | [SVG](native/module-reuse.svg) |
| Assembler Vidéo A + Vidéo B · `comparison` | [PNG](native/module-comparison.png) | [SVG](native/module-comparison.svg) |
| Motion · `motion` | [PNG](native/module-motion.png) | [SVG](native/module-motion.svg) |
| Texte dynamique · `dynamic-text` | [PNG](native/module-dynamic-text.png) | [SVG](native/module-dynamic-text.svg) |
| Quiz vidéo · `quiz-video` | [PNG](native/module-quiz-video.png) | [SVG](native/module-quiz-video.svg) |
| Animation des captures CapCut · `frame-animation` | [PNG](native/module-frame-animation.png) | [SVG](native/module-frame-animation.svg) |
| Variations visuelles · `visual-variation` | [PNG](native/module-visual-variation.png) | [SVG](native/module-visual-variation.svg) |
| Compilation rapide · `compilation` | [PNG](native/module-compilation.png) | [SVG](native/module-compilation.svg) |
| HyperFrames · `hyperframes` | [PNG](native/module-hyperframes.png) | [SVG](native/module-hyperframes.svg) |
| Vectoriser une illustration · `vectorize` | [PNG](native/module-vectorize.png) | [SVG](native/module-vectorize.svg) |
| Scripts agents · `scripts` | [PNG](native/module-scripts.png) | [SVG](native/module-scripts.svg) |
| Dossiers et prompts · `dossiers` | [PNG](native/module-dossiers.png) | [SVG](native/module-dossiers.svg) |
| Classification des médias · `media` | [PNG](native/module-media.png) | [SVG](native/module-media.svg) |

## États natifs partagés

| État | Maquette PNG | Source SVG |
|---|---|---|
| Précontrôle bloquant | [PNG](native/preflight-blocked.png) | [SVG](native/preflight-blocked.svg) |
| Opération en cours | [PNG](native/operation-running.png) | [SVG](native/operation-running.svg) |
| Prévisualisation d’artefact | [PNG](native/artifact-preview.png) | [SVG](native/artifact-preview.svg) |

## `/tools` — tableau de bord

| État | Maquette PNG | Source SVG |
|---|---|---|
| Sans projet lié | [PNG](web/dashboard-setup.png) | [SVG](web/dashboard-setup.svg) |
| Projet lié · données de maquette | [PNG](web/dashboard-ready.png) | [SVG](web/dashboard-ready.svg) |

## `/tools` — routes des 19 outils

| Outil | Maquette PNG | Source SVG |
|---|---|---|
| Paroles et transcription · `speech` | [PNG](web/tool-speech.png) | [SVG](web/tool-speech.svg) |
| Capture vidéo source · `captures` | [PNG](web/tool-captures.png) | [SVG](web/tool-captures.svg) |
| Nettoyage voix off · `voice` | [PNG](web/tool-voice.png) | [SVG](web/tool-voice.svg) |
| Pipeline audio Audacity · `audio` | [PNG](web/tool-audio.png) | [SVG](web/tool-audio.svg) |
| Transitions CapCut · `capcut` | [PNG](web/tool-capcut.png) | [SVG](web/tool-capcut.svg) |
| Convertir les légendes CapCut · `reuse` | [PNG](web/tool-reuse.png) | [SVG](web/tool-reuse.svg) |
| Assembler Vidéo A + Vidéo B · `comparison` | [PNG](web/tool-comparison.png) | [SVG](web/tool-comparison.svg) |
| Motion · `motion` | [PNG](web/tool-motion.png) | [SVG](web/tool-motion.svg) |
| Motion HyperFrames · `motion-hyperframes` | [PNG](web/tool-motion-hyperframes.png) | [SVG](web/tool-motion-hyperframes.svg) |
| Texte dynamique · `dynamic-text` | [PNG](web/tool-dynamic-text.png) | [SVG](web/tool-dynamic-text.svg) |
| Quiz vidéo · `quiz-video` | [PNG](web/tool-quiz-video.png) | [SVG](web/tool-quiz-video.svg) |
| Animation des captures CapCut · `frame-animation` | [PNG](web/tool-frame-animation.png) | [SVG](web/tool-frame-animation.svg) |
| Variations visuelles · `visual-variation` | [PNG](web/tool-visual-variation.png) | [SVG](web/tool-visual-variation.svg) |
| Compilation rapide · `compilation` | [PNG](web/tool-compilation.png) | [SVG](web/tool-compilation.svg) |
| HyperFrames · `hyperframes` | [PNG](web/tool-hyperframes.png) | [SVG](web/tool-hyperframes.svg) |
| Vectoriser une illustration · `vectorize` | [PNG](web/tool-vectorize.png) | [SVG](web/tool-vectorize.svg) |
| Scripts agents · `scripts` | [PNG](web/tool-scripts.png) | [SVG](web/tool-scripts.svg) |
| Dossiers et prompts · `dossiers` | [PNG](web/tool-dossiers.png) | [SVG](web/tool-dossiers.svg) |
| Classification des médias · `media` | [PNG](web/tool-media.png) | [SVG](web/tool-media.svg) |

## `/tools` — états du shell et des résultats

| État | Maquette PNG | Source SVG |
|---|---|---|
| Chargement | [PNG](web/state-loading.png) | [SVG](web/state-loading.svg) |
| Récupération protégée | [PNG](web/state-recovery.png) | [SVG](web/state-recovery.svg) |
| Terminal | [PNG](web/state-terminal.png) | [SVG](web/state-terminal.svg) |
| Opération locale | [PNG](web/state-operation.png) | [SVG](web/state-operation.svg) |
| Centre de résultats | [PNG](web/state-results.png) | [SVG](web/state-results.svg) |

La spécification, l’inventaire de sources et les règles avant implémentation se trouvent dans [implementation-spec.md](implementation-spec.md).
