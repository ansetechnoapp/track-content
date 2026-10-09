# Captures de diagnostic du build actuel

Toutes les images `*-current-fixture.png` de ce dossier viennent du binaire natif compilé avec `gui-diagnostics`, capturé en 1440 × 900 le 8 octobre 2026. Le profil Desktop et la racine `project/` sont des fixtures temporaires distinctes, sous `%TEMP%`; la racine de projet ne contient aucun projet. Aucune commande de production n’a été exécutée. Le réglage de thème est `Automatique`, qui s’affiche clair dans ces captures; les images natives fournies par l’utilisateur montrent son thème sombre.

Ces captures prouvent uniquement le rendu de la page et de l’état indiqués. Les écrans de modules sont capturés sans projet, brouillon, média ni opération active; ils ne démontrent pas les parcours après sélection d’un projet. Les captures d’images ne sont pas des maquettes et leur géométrie n’est pas une proposition de refonte.

## Destinations natives et ressources

| Écran / état | Capture |
|---|---|
| Accueil · aucun projet actif | [home-current-fixture.png](home-current-fixture.png) |
| Projets · registre vide, première synchronisation en attente | [projects-fixture.png](projects-fixture.png) |
| Opérations et résultats · état initial isolé | [history-current-fixture.png](history-current-fixture.png) · [avant v5.24](history-current-v524-active-empty.png) · [après, projet actif](history-current-v524-active-empty-final.png) · [après, projectless](history-current-v524-projectless-final.png) · [manifeste v5.24](history-current-v524-manifest.json) |
| Nouvelle production · ancienne capture projectless conservée | [production-current-fixture.png](production-current-fixture.png) · [avant v5.21](production-current-v521-projectless.png) · [après, catalogue actif](production-current-v521-active-final.png) · [après, brief actif](production-current-v521-brief-active-final.png) · [manifeste après implémentation](production-current-v521-implementation-manifest.json) |
| Import · état initial | [import-current-fixture.png](import-current-fixture.png) |
| Sites et médias · WebView vide | [sites-current-fixture.png](sites-current-fixture.png) |
| Sites · erreur de lecture des favoris | [sites-favorites-error-current-fixture.png](sites-favorites-error-current-fixture.png) |
| Sites · gestionnaire de favoris ouvert | [sites-favorites-manager-current-fixture.png](sites-favorites-manager-current-fixture.png) |
| Paramètres · valeurs par défaut du profil temporaire | [settings-current-fixture.png](settings-current-fixture.png) |
| Outils web · WebView locale et journal diagnostique | [tools-current-fixture.png](tools-current-fixture.png) |
| Outils web · reprise du service demandée | [tools-recovery-current-fixture.png](tools-recovery-current-fixture.png) |
| Outils web · Terminal inférieur ouvert | [tools-terminal-current-fixture.png](tools-terminal-current-fixture.png) |
| Stickman · test mouvement sans image de référence chargée | [stickman-mocap-current-fixture.png](stickman-mocap-current-fixture.png) |
| Stickman · modèle de scène sans image de référence chargée | [stickman-template-current-fixture.png](stickman-template-current-fixture.png) |

## 18 modules natifs · aucun projet sélectionné

| Module | Capture |
|---|---|
| Paroles et transcription | [module-speech-current-v54.png](module-speech-current-v54.png) · build actuel 1600 × 1000; [manifeste vérifié](module-speech-current-v54-manifest.json); [ancienne capture](module-speech-current-fixture.png) |
| Quiz vidéo | [module-quiz-video-current-v58-active.png](module-quiz-video-current-v58-active.png) · projet de fixture actif; [état sans projet](module-quiz-video-current-v58-empty.png) · [manifeste des deux états](module-quiz-video-current-v58-manifest.json) |
| Texte dynamique | [module-dynamic-text-current-v53.png](module-dynamic-text-current-v53.png) · build actuel 1600 × 1000; voir [son manifeste](module-dynamic-text-current-v53-manifest.json) |
| Capture vidéo source | [module-captures-current-v52.png](module-captures-current-v52.png) · capture du binaire actuel; [ancienne capture archivée](module-captures-current-fixture.png) |
| Nettoyage voix off | [module-voice-current-fixture.png](module-voice-current-fixture.png) |
| Pipeline audio Audacity | [module-audio-current-v56.png](module-audio-current-v56.png) · build actuel 1600 × 1000; [manifeste vérifié](module-audio-current-v56-manifest.json); [ancienne capture](module-audio-current-fixture.png) |
| Transitions CapCut | [module-capcut-current-v57.png](module-capcut-current-v57.png) · build actuel 1600 × 1000; [manifeste vérifié](module-capcut-current-v57-manifest.json); [ancienne capture](module-capcut-current-fixture.png) |
| Convertir les légendes CapCut | [module-reuse-current-v510-empty.png](module-reuse-current-v510-empty.png) · [fixture active](module-reuse-current-v510-active.png) · [manifeste](module-reuse-current-v510-manifest.json) |
| Assembler Vidéo A + Vidéo B | [module-comparison-current-v511-empty.png](module-comparison-current-v511-empty.png) · [fixture active](module-comparison-current-v511-active.png) · [manifeste](module-comparison-current-v511-manifest.json) |
| Motion | [fixture active et sans sélection, build actuel v5.12](module-motion-current-v512-active.png) · [sans projet](module-motion-current-v512-empty.png) · [manifeste de comparaison](module-motion-current-v512-manifest.json); [ancienne capture claire archivée](module-motion-current-fixture.png) |
| Templates vidéo HyperFrames | [fixture active, template initial sans média](module-motion-templates-current-v513-active.png) · [sans projet](module-motion-templates-current-v513-empty.png) · [manifeste de comparaison](module-motion-templates-current-v513-manifest.json) |
| Texte dynamique | [module-dynamic-text-current-fixture.png](module-dynamic-text-current-fixture.png) |
| Quiz vidéo | [module-quiz-video-current-fixture.png](module-quiz-video-current-fixture.png) |
| Animation des captures CapCut | [module-frame-animation-current-fixture.png](module-frame-animation-current-fixture.png) |
| Variations visuelles | [module-visual-variation-current-fixture.png](module-visual-variation-current-fixture.png) |
| Compilation rapide | [avant v5.25, actif](module-compilation-current-v525-active.png) · [avant v5.25, projectless](module-compilation-current-v525-projectless.png) · [après v5.25, actif](module-compilation-current-v525-active-final.png) · [après v5.25, projectless](module-compilation-current-v525-projectless-final.png) · [manifeste v5.25](module-compilation-current-v525-manifest.json) |
| HyperFrames | [module-hyperframes-current-fixture.png](module-hyperframes-current-fixture.png) |
| Vectoriser une illustration | [module-vectorize-current-fixture.png](module-vectorize-current-fixture.png) |

## Compilation rapide · capture recoupée au code courant — 8 octobre 2026

Les captures [sans projet](module-compilation-current-v514-empty.png) et [avec liaison synthétique, sans rapport](module-compilation-current-v514-active.png) viennent du binaire `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, à 1600 × 1000. Elles ont été reprises après avoir constaté que `module-compilation-current-fixture.png` précédait de plusieurs heures la version actuelle de `compilation_ui.rs`; l’ancienne capture est conservée mais n’est plus preuve du rendu courant. La fixture active est `gui-fixture` / `GUI-FIXTURE-DRAFT`, sans média ni inspection. Aucun bouton n’a été actionné; révision 1, zéro run/tâche. Voir le [manifeste v5.14](module-compilation-current-v514-manifest.json).

## Compilation rapide · comparaison après refonte v5.25 · 9 octobre 2026

Les captures [avant avec liaison synthétique](module-compilation-current-v525-active.png) et [avant sans projet](module-compilation-current-v525-projectless.png) viennent du binaire `gui-diagnostics` SHA-256 `7a0cf59c3cdfe76d1dee12be762d38f095a3dbad072092318467491d3704352a`. Les captures [après avec liaison synthétique](module-compilation-current-v525-active-final.png) et [après sans projet](module-compilation-current-v525-projectless-final.png) viennent du binaire SHA-256 `ed0527ee6a19dc1c9edb9594372adc3cac8693b29f735d314bfdd37b5e8f6799`. Toutes sont en 1600 × 1000; profils temporaires, `gui-fixture` révision 1, zéro média, rapport, run, tâche ou action de production. Le [manifeste v5.25](module-compilation-current-v525-manifest.json) consigne les empreintes et les gardes. Seuls les états projectless et actif sans rapport ont été réorganisés; le parcours après inspection reste à reprendre.
| Scripts agents | [capture historique](module-scripts-current-fixture.png) · [avant v5.18](module-scripts-current-v518-before.png) · [après, actif](module-scripts-current-v518-active-final.png) · [après, sans projet](module-scripts-current-v518-projectless-final.png) · [après, étroit](module-scripts-current-v518-active-narrow-final.png) · [manifeste de comparaison](module-scripts-current-v518-implementation-manifest.json) |
| Dossiers et prompts | [ancienne capture de base](module-dossiers-current-fixture.png) · [projectless v5.17](module-dossiers-current-v517-projectless-clean.png) · [fixture active, liste non sélectionnée](module-dossiers-current-v517-active-list-clean.png) · [manifeste v5.17](module-dossiers-current-v517-manifest.json) |
| Classification des médias | [capture projectless v5.16](module-media-current-v516-empty.png) · [fixture active sans média](module-media-current-v516-active.png) · [manifeste](module-media-current-v516-manifest.json) · [capture historique antérieure au code courant](module-media-current-fixture.png) |

## Animation des captures CapCut · trois états de contexte · 8 octobre 2026

Les captures [sans projet](module-frame-animation-current-v59-empty.png), [liée à une fixture synthétique sans média avec Contexte visible](module-frame-animation-current-v59-active.png) et [la même fixture, Contexte replié](module-frame-animation-current-v59-active-context-hidden.png) proviennent du même binaire `gui-diagnostics`, viewport 1600 × 1000. La fixture active est `gui-fixture` / `GUI-FIXTURE-DRAFT`; sa révision reste 1 et les tables `runs` et `tasks` restent vides. Pour la troisième capture, seule la préférence de visibilité du panneau a été changée dans le profil temporaire. `actionParityTested` est faux. Voir [manifest complet et empreintes](module-frame-animation-current-v59-manifest.json).

## Convertir les légendes CapCut · états projectless et actif · 8 octobre 2026

Les captures [sans projet](module-reuse-current-v510-empty.png) et [avec la fixture synthétique liée, sans run](module-reuse-current-v510-active.png) viennent du même build `gui-diagnostics`, en 1600 × 1000. Le contexte actif est `gui-fixture` / `GUI-FIXTURE-DRAFT`, titre synthétique, révision 1, source native. Les profils temporaires ont zéro run et tâche; aucune conversion ni préflight n’a été lancé. Voir [manifeste et empreintes](module-reuse-current-v510-manifest.json). Les images proposées [avec la fixture](../../v5.10-caption-conversion-console/native/caption-conversion-active.png) et [sans projet](../../v5.10-caption-conversion-console/native/caption-conversion-needs-project.png) sont enregistrées dans le même manifeste avec leurs empreintes et dimensions.

## Assembler Vidéo A + Vidéo B · états actif et sans projet · 8 octobre 2026

Les captures [actives, au sommet de la page](module-comparison-current-v511-active.png) et [sans projet actif](module-comparison-current-v511-empty.png) viennent du build `gui-diagnostics` SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`, en 1600 × 1000. La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` reste à la révision 1 et son registre média est vide; aucun import, préflight, export ou ajout CapCut n’a été lancé. La capture active est prise en haut de la longue page, tandis que les autres sections ont été auditées dans le code. Le [manifeste vérifié](module-comparison-current-v511-manifest.json) répertorie aussi les cinq propositions v5.11 et leurs empreintes. `actionParityTested` reste faux.

## Animation des captures CapCut · trois états de contexte · 8 octobre 2026

Les captures [sans projet](module-frame-animation-current-v59-empty.png), [liée à une fixture synthétique sans média avec Contexte visible](module-frame-animation-current-v59-active.png) et [la même fixture, Contexte replié](module-frame-animation-current-v59-active-context-hidden.png) proviennent du même binaire `gui-diagnostics`, viewport 1600 × 1000. La fixture active est `gui-fixture` / `GUI-FIXTURE-DRAFT`; sa révision reste 1 et les tables `runs` et `tasks` restent vides. Pour la troisième capture, seule la préférence de visibilité du panneau a été changée dans le profil temporaire. `actionParityTested` est faux. Voir [manifest complet et empreintes](module-frame-animation-current-v59-manifest.json).

## Texte dynamique · état vide audité · 8 octobre 2026

La capture [module-dynamic-text-current-v53.png](module-dynamic-text-current-v53.png) provient du binaire `gui-diagnostics` (SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`), en 1600 × 1000. Aucun projet, lien CapCut, résultat, demande de rendu ou exécution active n’est présent. Le draft par défaut est néanmoins valide : 6 cues, 31 caractères, 30 secondes; les actions SRT/JSON restent disponibles et celles qui exigent un projet sont désactivées. `actionParityTested` reste faux.

## Paroles et transcription · aucun projet ni vidéo · 8 octobre 2026

La capture [module-speech-current-v54.png](module-speech-current-v54.png) provient du même build et viewport. Aucun projet, brouillon CapCut, média ni rapport n’est actif. Le précontrôle de revue affiche ses six blocages; l’actualisation des sources, l’import JSON et les exports de revue/demande restent disponibles. Les actions qui dépendent d’une source, d’une liaison ou d’une revue valide restent désactivées. Voir [le manifeste vérifié](module-speech-current-v54-manifest.json); aucune action n’a été exécutée.

## Pipeline audio Audacity · sans projet ni fichier · 8 octobre 2026

La capture [module-audio-current-v56.png](module-audio-current-v56.png) provient du même build et viewport. Aucun projet Desktop, fichier `.aup3`, liaison, statut watcher ou run n’est chargé. Les contrôles santé/relecture et les commandes de surveillance restent accessibles; les actions exigeant un fichier, une variante ou une liaison valide sont désactivées. Aucune action n’a été exécutée. Voir [le manifeste vérifié](module-audio-current-v56-manifest.json).

## Nouvelle production · capture du build actuel

La capture [production-current-v52.png](production-current-v52.png) a été prise après la dernière compilation de l’exécutable actuel (`gui-diagnostics`, SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`) à 1600 × 1000. La fixture est vide : aucun projet actif, aucun plan, aucune entrée de source. Le manifeste indique qu’aucune révision, commande de production ou décision humaine n’a été créée. Cette capture remplace l’ancienne comme preuve du rendu actuel de Nouvelle production; l’ancienne reste archivée.

## Deux états actifs de diagnostic · 1600 × 1000

Ces captures proviennent du build `gui-diagnostics` indiqué dans [active-state-review-manifest.json](active-state-review-manifest.json). Elles montrent un projectId et un draftId **synthétiques** dans un profil isolé. `fixtureRevisionUnchanged` est vrai; aucun plan agent ni aucune décision humaine n’a été créé. `actionParityTested` reste faux.

| Écran | État capturé | Capture |
|---|---|---|
| Voix | Fixture active; registre partagé en chargement; texte TTS vide; aucune prise locale sélectionnée. Le bas des réglages/actions est hors champ. | [module-voice-active-fixture.png](module-voice-active-fixture.png) |
| Vectorize | Capture historique avant refonte : fixture active, aucun rapport ni image sélectionnée. Les boutons visibles sont des sélecteurs de formulaire actifs, pas des commandes de rendu. | [module-vectorize-active-fixture.png](module-vectorize-active-fixture.png) |

## Vectorize · comparaison après refonte v5.26 · 9 octobre 2026

Les captures [après avec liaison synthétique](module-vectorize-current-v526-linked-final.png) et [après sans projet](module-vectorize-current-v526-projectless-final.png) viennent du même build `gui-diagnostics`, SHA-256 `c54f58fd560cd898a4b5e5efa4bd84dac05d5b4706732ad6b3d8b296d29e916b`, à 1600 × 1000. Les colonnes Ressources, Aperçu et Inspecteur sont alignées; le message du plateau est centré et les trois sélecteurs restent visibles. La fixture active `gui-fixture` / `GUI-FIXTURE-DRAFT` ne contient aucun média, le rapport n’est pas chargé et sa révision reste 1. Aucun formulaire ou contrôle d’action n’a été ouvert. La garde projectless désactive l’actualisation et conserve les sélecteurs. Profils et racines isolés sous `%TEMP%`; zéro plan, run, tâche, décision ou commande exécutée. Voir le [manifeste avec empreintes](module-vectorize-current-v526-manifest.json) et les [notes code–capture–maquette](../../v5.26-vectorize-canvas-workspace/implementation-notes.md).

## Intégration web `/tools`

Le serveur web déjà actif sur `127.0.0.1:3100` a été inspecté en navigateur via l’interface Codex à 1280 × 720. `GET /tools` affiche l’accueil sans projet : création/liaison demandée, export du stockage navigateur et opérations vides. Des routes d’outils testées (`?tool=speech`, `?tool=vectorize`) affichent la garde `StudioProjectRequired` tant qu’aucun projet Studio lié n’est actif. Le code de `renderTools()` applique cette même garde aux routes qui nécessitent ce contexte; Dossiers et prompts reste l’exception projectless. Ces observations ne remplacent pas une capture de l’interface des outils avec projet, média et états opérationnels. Aucun projet n’a été créé pour débloquer ces pages.

Le mode WebView natif est une autre surface : la capture fournie par l’utilisateur montre le message local `/tools` à vérifier, une WebView vide, le Terminal et Ports. Les captures diagnostiques `tools-*` documentent un état de fixture et ne prétendent pas représenter tous les comportements WebView2.

## Motion Studio · fixture active et état sans projet · 8 octobre 2026

Les captures à 1600 × 1000 du build `gui-diagnostics` [avec fixture active sans séquence](module-motion-current-v512-active.png) et [sans projet actif](module-motion-current-v512-empty.png) sont décrites dans le [manifeste](module-motion-current-v512-manifest.json). La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` reste à la révision 1, sans média, sélection Motion, demande ni résultat; aucun run ni tâche n’a été créé.

La [proposition Motion v5.12](../../v5.12-motion-canvas/README.md) remplace les liens horizontaux des 53 séquences par une bibliothèque verticale, donne une scène centrale au canevas et regroupe contenu/style/médias dans un inspecteur. La vue « Maison · 5 s pro » illustre uniquement les valeurs du bouton preset natif; la fixture capturée reste vide. Le canevas 9:16 corrige un décalage réel : le format du draft suit `9:16`, alors que le painter actuel réserve un cadre fixe 16:9. Les actions de demande, préflight et rendu restent séparées; aucun rendu n’est prétendu existant.

## Templates vidéo HyperFrames · fixture active et garde sans projet · 8 octobre 2026

Les captures à 1600 × 1000 [avec le draft initial sans média](module-motion-templates-current-v513-active.png) et [sans projet actif](module-motion-templates-current-v513-empty.png) viennent du même build `gui-diagnostics`, SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`. Le draft est créé en mémoire depuis le premier template : `visual-story-chronological`, 30 s et 60 slots vides; il n’est pas persisté. La révision de la fixture reste 1. Aucune image, demande, opération ou tâche n’a été créée. Voir le [manifeste avec empreintes](module-motion-templates-current-v513-manifest.json).

La proposition [v5.13 Atelier HyperFrames](../../v5.13-hyperframes-workshop/README.md) sépare le catalogue (121 classiques + 2 chaînes), la fiche modèle, le storyboard et le contrôle/résultats. Une vue pipeline reprend les 14 étapes catalogue d’« Explainer vertical modulaire »; elle ne représente pas une exécution. La proposition projectless conserve la garde native et masque l’éditeur. Les états avec médias, préflight moteur, rendu et résultats réels restent non observés.

## Variations visuelles · liaison synthétique et garde projectless · 8 octobre 2026

Les captures [sans projet](module-visual-variation-current-v515-empty.png) et [avec liaison synthétique](module-visual-variation-current-v515-active.png) proviennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000. La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` a des titres égaux, mais aucun média, rapport, sélection ou reçu watcher. Aucun raccourci n’a été actionné. Le [manifeste avec empreintes](module-visual-variation-current-v515-manifest.json) confirme zéro run/tâche et `actionParityTested: false`.

## Classification des médias · projectless et catalogue actif vide · 8 octobre 2026

Les captures [sans projet](module-media-current-v516-empty.png) et [avec la fixture synthétique et son catalogue vide](module-media-current-v516-active.png) viennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000. La fixture a `projectId=gui-fixture`, `draftId=GUI-FIXTURE-DRAFT`, révision 1, `media: []`, zéro opération, run et tâche. Aucune action n’a été exécutée. Voir le [manifeste et les empreintes](module-media-current-v516-manifest.json).

## Dossiers et prompts · deux captures de registre isolé · 8 octobre 2026

Les captures [sans projet et sans dossier](module-dossiers-current-v517-projectless-clean.png) et [avec la fixture synthétique active et un dossier non sélectionné](module-dossiers-current-v517-active-list-clean.png) viennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000. Les deux racines `project/` sont temporaires et isolées; la racine active contient uniquement le faux dossier `00000001`. Aucun document n’a été ouvert, aucune importation/création ni audit n’a été lancé, et aucun `project/` réel n’a été consulté. Le chemin d’import est un placeholder. La capture active montre que le dock d’informations réduit et masque une partie de la colonne d’import. Voir le [manifeste avec empreintes](module-dossiers-current-v517-manifest.json) et la [comparaison v5.17](../../v5.17-dossier-studio/implementation-notes.md).

## Scripts agents · comparaison avant/après v5.18 · 9 octobre 2026

La [baseline active](module-scripts-current-v518-before.png) montre la liste/formulaire côte à côte du binaire de diagnostic SHA-256 `62557ebf0604cb745f906721f754ff9df95f0b0e1445307b50301aadf7bd2824`. Les captures après refonte [actif](module-scripts-current-v518-active-final.png), [sans projet](module-scripts-current-v518-projectless-final.png) et [étroit](module-scripts-current-v518-active-narrow-final.png) viennent du build SHA-256 `ab7e29dfc6b12860ee4707f823e60b4e1b92f1c1441b6dcebd40459788370826`. La fixture active et son brouillon restent synthétiques; le registre actuel fournit 97 actions, et aucun plan ou script n’a été exécuté. Le thème Auto apparaît clair. Les étapes de précontrôle, confirmation, run et erreur n’ont pas été actionnées ni capturées. Voir le [manifeste détaillé](module-scripts-current-v518-implementation-manifest.json), les [notes v5.18](../../v5.18-agent-script-ops/README.md) et la [baseline historique conservée](module-scripts-current-v518-manifest.json).

## Projets et import natif · racine synthétique isolée · 8 octobre 2026

Les captures [Projets avec fixtures](projects-current-v519-active.png) et [Import sans source sélectionnée](import-current-v519-empty-sources.png) viennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000. `TRACK_CONTENT_PROJECT_ROOT` pointait vers une racine synthétique isolée sous `%TEMP%`, créée pour ce diagnostic; le registre de production n’a pas été lu. La fixture active et les entrées d’exemple sont synthétiques. Aucune synchronisation manuelle, création, importation ou activation n’a été déclenchée; zéro run, tâche et opération. Le thème Auto apparaît clair. Voir le [manifeste des deux captures et des six propositions](projects-current-v519-manifest.json) et les [maquettes v5.19](../../v5.19-project-control/README.md).

## Opérations et résultats · comparaison avant/après v5.24 · 9 octobre 2026

La capture [avant implémentation](history-current-v524-active-empty.png) et la capture [après avec projet synthétique actif](history-current-v524-active-empty-final.png) sont comparées à 1600 × 1000. La capture [projectless après implémentation](history-current-v524-projectless-final.png) documente les portées distinctes : plans natifs et scripts `desktop-global` restent consultables, opérations et artefacts attendent un projet actif. Le profil et le registre sont isolés sous TEMP; le projet synthétique reste à la révision 1, sans run, tâche, opération, artefact ni média ouvert. Les deux captures après viennent du binaire `gui-diagnostics` SHA-256 `7a0cf59c3cdfe76d1dee12be762d38f095a3dbad072092318467491d3704352a`. Le [manifeste v5.24](history-current-v524-manifest.json) conserve les empreintes des images, du binaire et des maquettes de référence. Aucune interaction n’a été exécutée; la parité d’action et les états non vides restent à vérifier.

## Opérations et résultats · historique actif vide · 8 octobre 2026

La capture [avec fixture active et sans résultat](history-current-v520-active.png) a été prise à 1600 × 1000 dans le build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`. Le profil Desktop et le registre projet sont synthétiques et isolés sous `%TEMP%`. Le projet `gui-fixture` reste à la révision 1; zéro run, tâche, opération et artefact; aucune interaction GUI ni lecture de média. Le thème Auto s’affiche clair. Voir le [manifeste](history-current-v520-manifest.json) et les [propositions v5.20](../../v5.20-operations-desk/README.md).

## Paramètres · capture du build courant avec tiroir modules fermé · 8 octobre 2026

La capture fraîche [Paramètres projectless](settings-current-v522.png) provient du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000. Profil et racine projet vides sont temporaires; thème Auto détecté clair, densité Standard, bibliothèque/context/terminal fermés, panneau droit visible, position Terminal en bas et aucun projet actif. Les interactions sont neutralisées. Voir le [manifeste](settings-current-v522-manifest.json) et la [proposition corrigée v5.22](../../v5.22-verified-preferences/README.md).

## Nouvelle production · captures actuelles, actif synthétique et projectless · 8 octobre 2026

Les captures [avec projet synthétique](production-current-v521-active.png) et [sans projet](production-current-v521-projectless.png) proviennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000. Les deux profils sont isolés sous `%TEMP%`; aucune base ou racine de production n’a été lue. Aucun plan, décision humaine, run, tâche ou opération n’a été créé, aucun média réel n’a été ouvert et aucune action GUI n’a été activée. Voir le [manifeste et les empreintes](production-current-v521-manifest.json) et les [propositions v5.21](../../v5.21-production-flow/README.md).

## Nouvelle production · rendu après refonte v5.21 · 9 octobre 2026

Six captures du nouveau parcours proviennent du binaire `gui-diagnostics` SHA-256 `62557ebf0604cb745f906721f754ff9df95f0b0e1445307b50301aadf7bd2824`. Elles couvrent le [catalogue avec projet actif](production-current-v521-active-final.png), le [catalogue projectless](production-current-v521-projectless-final.png), le [brief actif](production-current-v521-brief-active-final.png), le [brief projectless](production-current-v521-brief-projectless-final.png), le [catalogue à 980 × 680](production-current-v521-active-narrow-final.png) et le [brief à 980 × 680](production-current-v521-brief-active-narrow-final.png). Le profil projectless et le `projectId gui-fixture` actif sont synthétiques, sous `%TEMP%`; thème Auto rendu clair. Aucun plan, tâche, run, média ou décision n’a été créé. Les vues Plan et Revue nécessitant un état persistant ne sont pas capturées. Le [manifeste avec dimensions, empreintes et limites](production-current-v521-implementation-manifest.json) complète les [notes de la refonte](../../v5.21-production-flow/implementation-notes.md).


La capture [Paramètres post-implémentation](settings-current-v522-final.png) vient du build `gui-diagnostics` compilé après la réorganisation en colonnes et le renforcement des titres. Elle reprend le même profil TEMP projectless que la capture de départ. SHA-256 de l’image et du binaire dans [le manifeste v5.22](settings-current-v522-manifest.json); aucune interaction n’a été simulée.


La capture fraîche [Accueil agents projectless v5.23](home-current-v523-projectless.png) vient du binaire natif `gui-diagnostics` SHA-256 `25dc05e30e6712f1ee75dcb18abcf9345b8158e10ce0f33c12666db3df995eaa`, en 1600 × 1000. Le profil et la racine projet sont synthétiques et sous TEMP; tous les compteurs sont nuls et le CTA de plan reste désactivé. Le [manifeste](home-current-v523-manifest.json) documente les empreintes, sans interaction.

La capture [Accueil après implémentation v5.23](home-current-v523-final.png) vient du build natif `gui-diagnostics` SHA-256 `1ac4cd8c03aff3450c1c7b712791ce19593a486c8049f08d6db3963553dcfcc2`, en 1600 × 1000. Elle réutilise le profil synthétique projectless; aucun projet, plan, run, tâche ou erreur n’a été ajouté. L’image est empreintée dans le [manifeste v5.23](home-current-v523-manifest.json).

Les captures [Opérations avant v5.24](history-current-v524-active-empty.png), [après avec fixture active](history-current-v524-active-empty-final.png) et [après projectless](history-current-v524-projectless-final.png) comparent le journal initial aux deux états du nouvel écran natif. Le [manifeste v5.24](history-current-v524-manifest.json) consigne l’exécutable, les empreintes, la fixture et les limites de validation.
