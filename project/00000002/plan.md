# Plan de production — dossier `00000002`

## Classification et profil de production

- **Statut :** thème, texte parlé et narration audio confirmés; Vivienne approuvée. L’utilisateur a validé l’audio complet dans **Outils web → Vue d’ensemble → À écouter et valider**. Le MP3 Edge TTS mesure 25,97 s. L’audit correct compte 77 mots parlés et les 77 repères WordBoundary s’alignent tous au texte; le SRT est complet. La durée mesurée reste sous la cible initiale estimée de 30 à 45 s; l’audio approuvé est conservé tel quel. L’import global Studio/D1 a été appliqué le 2026-10-06 dans le profil Desktop partagé : 7 projets, 10 révisions historiques et 7 liaisons ajoutés, sans conflit ni liaison bloquée. Le projet `00000002` et sa liaison CapCut exacte sont vérifiés, avec `native_business_available: true`. Aucun import documentaire séparé n’a été effectué : Desktop lit directement le registre canonique `project/`, et le code refuse d’en créer une copie. Six auditions Edge TTS françaises sont conservées dans le même espace de revue.
- **Type éditorial principal :** motivation / inspiration sportive. C’est la promesse faite au public — l’encourager à persévérer dans l’entraînement — et non une technique de montage. Ce type personnalisé n’est pas l’une des six valeurs fixes de Studio; la valeur actuellement enregistrée dans Studio reste l’ancienne classification tant qu’un chemin pris en charge n’a pas été confirmé.
- **Approche de production :** la narration et ses 77 repères sont approuvés. L’analyse rythmique a réparti l’audio en quatre étapes; aucun visuel sportif pertinent n’a été trouvé dans le brouillon CapCut lié, dont les plans montrent une cabane. Une composition vectorielle originale a donc été créée et animée dans HyperFrames, avec dix légendes minutées. La prochaine porte est l’approbation Desktop d’un rendu aperçu; après revue, le montage final ira dans CapCut sur une nouvelle piste sans toucher aux pistes existantes.
- **Forme narrative :** voix off française directe, énergique et encourageante. Le texte étant confirmé, produire d’abord une audition Edge TTS; attendre sa validation explicite avant la narration complète. La validation de l’audio complet précède le minutage et les légendes.
- **Approche visuelle et montage :** vertical 9:16, durée cible de 30 à 45 secondes, animation continue. HyperFrames prépare l’animation; CapCut reste l’éditeur final et reçoit le résultat sur une nouvelle piste, sans modifier les pistes existantes.
- **Faits observés :** Studio et CapCut portent le titre exact `La discipline bat la motivation`; le même `projectId` et le même `draftId` ont été conservés. Le brouillon contient 99,3 secondes de vidéo de construction d’une cabane, 82 segments sur deux pistes vidéo et une piste d’effets, sans texte ni audio. Aucun média sportif n’y est documenté.
- **Ressources disponibles :** l’audio Edge TTS approuvé, son SRT complet et une composition HyperFrames hors ligne en quatre scènes; les illustrations sont des dessins SVG originaux. Le brouillon CapCut lié demeure intact.
- **Ressources manquantes / décisions à préciser :** le public précis et la destination restent à renseigner sans bloquer l’aperçu vertical. Le MP4 aperçu v1 est rendu et vérifié; la décision en attente porte maintenant sur sa revue visuelle avant tout ajout à CapCut.
- **Nouveau titre approuvé :** `La discipline bat la motivation`.

## Objectif et livrable

- **Objectif confirmé :** produire une vidéo de motivation sportive courte intitulée `La discipline bat la motivation`.
- **Livrable attendu :** narration audio et vidéo finale animée; assemblage final dans le brouillon CapCut actuellement lié.
- **Public et destination :** à préciser.
- **Format :** vidéo verticale 9:16 (format déjà consigné); durée cible de 30 à 45 secondes.

## Direction confirmée

- **Demande confirmée :** vidéo sur la motivation, spécifiquement le sport.
- **Angle retenu pour le brouillon :** la discipline aide à continuer les jours où l’envie d’entraînement baisse.
- **Ton retenu pour le brouillon :** énergique, direct et encourageant, sans promesse irréaliste.
- **Titre CapCut / Studio :** `La discipline bat la motivation`, vérifié identique dans Studio et CapCut le 2026-10-04.

## Texte de narration — version 1 approuvée

> Tu attends d’avoir envie de t’entraîner ? C’est souvent là qu’on repousse à demain. Pourtant, tu n’as pas besoin d’une journée parfaite. Juste d’un premier pas. Lace tes chaussures. Commence doucement. Une répétition après l’autre. Quand l’envie baisse, garde le cap et respecte ton rythme. Tu n’as pas besoin d’être le meilleur aujourd’hui. Tiens la promesse que tu t’es faite, puis reviens demain. La motivation peut te lancer. La discipline te fait continuer. La discipline bat la motivation.

- **Durée visée initiale :** environ 35 à 45 secondes selon le débit et les pauses; estimation. L’audio complet approuvé mesure 25,97 secondes; il est conservé sans rallonge ni nouvelle génération.
- **État :** texte confirmé par l’utilisateur le 2026-10-04.
- **Étape actuelle :** étapes 1 à 3 confirmées; la composition HyperFrames v1 est écrite, animée et contrôlée par le moteur local Desktop 0.8.41. Le contrôle à 1,2 s, 8,7 s, 14,6 s, 18,7 s et 24,9 s donne 0 erreur, 0 avertissement et 10/10 contrastes conformes; les cinq images ont été inspectées manuellement. Le rendu aperçu `agent-run-b90edf3b-d074-424b-959d-c7b7ad16e878` est terminé : MP4 H.264, 1080 × 1920, 26 s, avec audio AAC stéréo 48 kHz; le registre Desktop contient aussi le WebM et le rapport vérifiés. Une image extraite à 13 s montre l’illustration vectorielle et le texte attendus. Le lecteur natif est raccordé au panneau latéral; l’instance visible n’a pas été observée après reconstruction. L’utilisateur doit encore examiner le mouvement complet avant toute modification CapCut.
- **À faire :** ouvrir le binaire Desktop de développement reconstruit. Dans les détails de l’exécution HyperFrames terminée, le bouton **Prévisualiser le MP4 dans le panneau de droite** charge le fichier dans **Aperçu vidéo**; le premier cadre apparaît après vérification SHA-256, puis **Lire** lance la lecture. Depuis le module HyperFrames, **Aperçu intégré** ouvre le même panneau. Après la revue visuelle de l’utilisateur et ses corrections éventuelles, préparer l’insertion protégée sur une nouvelle piste CapCut. Aucune piste CapCut n’a été modifiée.

## Progression narrative proposée (sans minutage)

| Ordre | Rôle narratif | Texte correspondant | État |
|---:|---|---|---|
| 1 | Hésitation avant l’entraînement | « Tu attends d’avoir envie de t’entraîner ? C’est souvent là qu’on repousse à demain. » | Texte parlé approuvé avec l’audio |
| 2 | Premier geste accessible | « Pourtant, tu n’as pas besoin d’une journée parfaite. Juste d’un premier pas. Lace tes chaussures. Commence doucement. » | Texte parlé approuvé avec l’audio |
| 3 | Persévérance à son rythme | « Une répétition après l’autre. Quand l’envie baisse, garde le cap et respecte ton rythme. » | Texte parlé approuvé avec l’audio |
| 4 | Engagement et conclusion | « Tu n’as pas besoin d’être le meilleur aujourd’hui. Tiens la promesse que tu t’es faite, puis reviens demain. La motivation peut te lancer. La discipline te fait continuer. La discipline bat la motivation. » | Texte parlé approuvé avec l’audio |

## Ressources et tâches

- Vivienne et le profil naturel sont approuvés. L’audio complet et le texte parlé qu’il contient sont approuvés par l’utilisateur; le rapport et le SRT sont synchronisés à ces paroles.
- Le 2026-10-06, l’aperçu D1 a indiqué 7 projets (6 actifs, 1 archivé), 10 révisions historiques, 7 liaisons sûres, aucun conflit ni lien bloqué; son empreinte était `35d21077bf66630889b950f53867faaceab4aa84495d6b757d8b06d7f787c224`. L’application a ajouté 7 projets, 10 révisions et 7 liaisons. `projects show projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952` confirme `native_business_available: true`, liaison `verified` et synchronisation vérifiée dans `C:\Users\kevin\.track-content\TrackContent\Desktop`.
- L’aperçu documentaire global a ensuite recensé 7 projets, 298 fichiers, 117 artefacts, 22 artefacts hérités, 17 exécutions héritées et 82 historiques non liés (2 208 551 355 octets à copier, aucune divergence). L’application a été refusée avant écriture par la garde de `DossierStore::apply_import_inner`: Desktop lit déjà `project/` comme registre canonique et désactive sa copie. Aucun fichier n’a été copié. Ne pas répéter cette copie; `dossiers list/show` lisent directement le registre source.
- Le script `audio.voice-audition` a terminé sous l’ordonnanceur partagé (512 Mio estimés, 1 thread CPU, verrou `voice-tts`); Edge TTS et le registre d’artefacts étaient disponibles avant la génération. Le reçu du run indique six artefacts `/tools` vérifiés et le rapport `public/production/00000002-voice-auditions/20261006175659352-f749878c/audition-report.json`.
- La décision de voix a été relue par le CLI : `approved`, Vivienne, batch `20261006175659352-f749878c`. Les auditions historiques restent dans le panneau **À écouter et valider**.
- La validation de l’audio complet est enregistrée dans **À écouter et valider**. Le texte, le rapport et le SRT utilisent 77 mots parlés; les 77 repères sont alignés au texte approuvé.
- Le rapport initial avait compté la ponctuation isolée « ? » comme un mot. Le comptage TTS est corrigé dans le générateur de narration, le moteur TTS, les auditions et le panneau Voix; aucun audio n’a été régénéré.
- À cette étape, inventorier les illustrations existantes pertinentes, proposer les images à générer pour les passages qui en bénéficient, puis animer toute la vidéo avec HyperFrames.
- Si des clips image-vers-vidéo de 8 secondes sont retenus, préparer exactement 12 prompts image distincts par clip et un prompt vidéo correspondant; cette règle ne s’applique pas à une animation HyperFrames faite d’illustrations fixes.
- Insérer le rendu et les éléments finaux dans CapCut sur une nouvelle piste, en conservant intactes les pistes vidéo et d’effets existantes.
- Les plans de cabane documentés ne servent pas à illustrer le sport; ne pas les traiter comme des ressources sportives.
- Le nom Studio/CapCut est aligné sur le titre approuvé; préserver les identifiants et la liaison existants.

## Validation et progression

- **Critères proposés :** thème sportif compréhensible dès l’accroche; narration et images cohérentes; format 9:16; ancienne timeline préservée; titre exact identique dans Studio et CapCut.
- **État :** titre, thème sportif, texte parlé, voix et narration approuvés; import D1 global effectué et projet Desktop vérifié. Import documentaire séparé bloqué par la garde qui protège le registre canonique; aucune copie réalisée. Les six auditions restent dans `/tools`; la narration complète de 25,97 s est approuvée. L’audit corrigé confirme 77/77 repères et le SRT complet. La composition passe ses contrôles et son MP4 aperçu est prêt pour revue visuelle; aucune piste CapCut n’a été modifiée.
- **Dernière mise à jour :** 2026-10-07
