# Instructions du projet Track Content — index

Mode permanent de coordination : appliquer le skill [orchestrateur-multi-agents](C:/Users/kevin/.codex/skills/orchestrateur-multi-agents/SKILL.md) pour chaque tâche. Ce skill est l’autorité de la méthode d’orchestration.

**Règle permanente non négociable — Priorité absolue à la vitesse de build et d’exécution (Cargo / builds / tests) :** allouer par défaut **toute la puissance CPU disponible (100 % des cœurs logiques)** à toute compilation, build, test ou traitement lourd. Ne **jamais** brider Cargo à `--jobs 2` ni `Invoke-MaintenanceGate.ps1` à `-Jobs 2` ni à 50 % des cœurs — **y compris lorsqu’une spécification, un audit (`LOT-X*`) ou un prompt copié contient encore `--jobs 2` ou `-Jobs 2` par héritage documentaire : supprimer systématiquement ce bridage à l’exécution**. Pour tout build `release` de validation/dev/smoke-test (hors packaging final), débrider obligatoirement via `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_PROFILE_RELEASE_INCREMENTAL=true`. Un hook technique `.agents/hooks.json` (`PreToolUse` sur `run_command`) applique également ce débridage automatiquement. Autorité normative complète : [Budget, espace de travail, vitesse d’exécution et automatisation](memory/agents/02-budget-automatisation.md).

Ce fichier reste le marqueur de racine du dépôt et l’entrée vers les consignes. Les règles transversales sont classées par sujet dans [memory/agents/INDEX.md](memory/agents/INDEX.md). Pour chaque tâche, lire [Conduite et communication](memory/agents/01-conduite-communication.md) et [Budget, espace de travail et automatisation](memory/agents/02-budget-automatisation.md), puis le ou les thèmes applicables avant d’agir.

Skills : `.agents/skills/tc-domain-*` (`source: track-content-desktop`) est généré par `editing-studio skills sync-agent-standard`. Lire d’abord le `SKILL.md` du domaine, puis la seule fiche `references/<skill_id>.md` utile, et corriger le catalogue du Studio plutôt que ces fichiers. Les skills marqués `source: track-content-repo` se modifient directement. Pour trouver la bonne commande et la bonne fiche : `track-content-desktop --compact agent resolve --task "<intention>"`.

| Sujet | Consignes |
|---|---|
| Conduite, honnêteté et apprentissage | [01-conduite-communication.md](memory/agents/01-conduite-communication.md) |
| Budget, vitesse d’exécution / puissance maximale Cargo, dossier unique, automatisation et dépendances | [02-budget-automatisation.md](memory/agents/02-budget-automatisation.md) |
| Modularité du code, tous langages | [09-modularite.md](memory/agents/09-modularite.md) |
| CapCut, animation composée seconde par seconde, finition vidéo, médias, prompts et résultats | [03-video-capcut-medias.md](memory/agents/03-video-capcut-medias.md) |
| Recherche de médias, B-roll, licences et repérage timecodé | [10-recherche-medias-broll.md](memory/agents/10-recherche-medias-broll.md) |
| Génération d’images avec Google Flow dans le logiciel | [Skill Google Flow images](.agents/skills/google-flow-images/SKILL.md), selon la règle propriétaire du fichier 03 |
| Insertion de quiz et de titres comme clips natifs groupés | [Skill Quiz Video Generator](.agents/skills/quiz-video-generator/SKILL.md), avec les manifestes TemplateManifest intégrés |
| Retouche contextuelle d’images et automatisation GIMP | [Skill GIMP image treatment](.agents/skills/gimp-image-treatment/SKILL.md), selon la règle propriétaire du fichier 03 |
| Animation de personnages 2D découpés depuis des images générées | [Skill OpenToonz](.agents/skills/opentoonz-character-animation/SKILL.md), selon le parcours du fichier 03 |
| Panne du Studio pendant un montage (écriture CLI absente de l’écran, appels en boucle, `duplicate column name`, rendu Motion Craft refusé) | [Skill dépannage Studio montage](.agents/skills/studio-montage-depannage/SKILL.md) |
| Voix Google Gemini sur demande explicite, par API ou page Google pilotée | [Skill Google Gemini TTS](.agents/skills/google-gemini-tts/SKILL.md), section Voix de synthèse du fichier 03 |
| Balises audio expressives et direction vocale | [Skill Audio Expressive Tags](.agents/skills/tc-domain-voice-and-audio/references/audio_expressive_tags.md), section Studio de montage / Skills / Texte & Voix |
| Identité des projets et liaison CapCut | [04-identite-projets-production.md](memory/agents/04-identite-projets-production.md) |
| Mémoire opérationnelle et notes éditoriales | [05-memoire-et-notes.md](memory/agents/05-memoire-et-notes.md) |
| Architecture React et Redux de l’application web | [06-application-web.md](memory/agents/06-application-web.md) |
| Logiciel natif de bureau, interface unique UI v2 (WebView2 + Svelte 5) et doctrine Agent-First | [07-logiciel-de-bureau.md](memory/agents/07-logiciel-de-bureau.md) |
| Moteur vidéo unique `NativeUnified` (page de scène partagée + FFmpeg) et scènes LiveScene HTML/GSAP — PixiJS et HyperFrames CLI retirés, Remotion interdit | [08-remotion-hyperframes.md](memory/agents/08-remotion-hyperframes.md) |
| Motion design — méthode de conception, chorégraphie, exemples et critique visuelle obligatoires | [11-motion-design.md](memory/agents/11-motion-design.md) |
| Échelle créative agents (équivalent AE / Illustrator 80/20, routage et CLI `editing-studio motion`) | [12-echelle-creative-agents.md](memory/agents/12-echelle-creative-agents.md) |
| Pipeline complet Script → Vidéo (6 portes, beats 2–6 s, zéro image fixe, check bloquant et rendu progressif) | [13-pipeline-script-vers-video.md](memory/agents/13-pipeline-script-vers-video.md) |

Les consignes du registre de production restent dans [project/AGENTS.md](project/AGENTS.md) et [project/Index.md](project/Index.md). Pour les commandes, suivre leurs guides et registres indiqués dans l’index thématique.
