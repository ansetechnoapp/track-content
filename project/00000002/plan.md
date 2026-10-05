# Plan de production — dossier `00000002`

## Classification et profil de production

- **Statut :** thème et texte de narration confirmés; l’utilisateur a autorisé l’import complet. Une commande CLI Dossiers à aperçu fingerprinté et confirmation explicite est disponible; l’application reste bloquée tant que les projets Desktop et leurs liaisons exactes ne sont pas présents. L’audition Edge TTS reste soumise à l’approbation Desktop.
- **Type éditorial principal :** motivation / inspiration sportive. C’est la promesse faite au public — l’encourager à persévérer dans l’entraînement — et non une technique de montage. Ce type personnalisé n’est pas l’une des six valeurs fixes de Studio; la valeur actuellement enregistrée dans Studio reste l’ancienne classification tant qu’un chemin pris en charge n’a pas été confirmé.
- **Approche de production :** écrire et faire valider la narration avant toute génération audio. Après validation de l’audio, établir le texte minuté et les légendes, proposer les moments pertinents pour générer des images, puis combiner ces images avec les illustrations existantes qui correspondent au sport. Animer l’ensemble du début à la fin avec HyperFrames; importer le rendu final dans CapCut.
- **Forme narrative :** voix off française directe, énergique et encourageante. Le texte étant confirmé, produire d’abord une audition Edge TTS; attendre sa validation explicite avant la narration complète. La validation de l’audio complet précède le minutage et les légendes.
- **Approche visuelle et montage :** vertical 9:16, durée cible de 30 à 45 secondes, animation continue. HyperFrames prépare l’animation; CapCut reste l’éditeur final et reçoit le résultat sur une nouvelle piste, sans modifier les pistes existantes.
- **Faits observés :** Studio et CapCut portent le titre exact `La discipline bat la motivation`; le même `projectId` et le même `draftId` ont été conservés. Le brouillon contient 99,3 secondes de vidéo de construction d’une cabane, 82 segments sur deux pistes vidéo et une piste d’effets, sans texte ni audio. Aucun média sportif n’y est documenté.
- **Ressources disponibles :** le brouillon CapCut existant et sa timeline; l’inventaire des illustrations sportives existantes reste à faire après validation de l’audio.
- **Ressources manquantes / décisions à préciser :** écouter et valider l’audition Edge TTS; après choix de la voix, générer puis faire valider la narration complète, minuter le texte et les légendes, inventorier les illustrations pertinentes, proposer les images à générer et animer avec HyperFrames. Le public précis et la destination restent à renseigner; ils ne bloquent pas cette première audition verticale généraliste.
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

> Tu attends d’avoir envie pour t’entraîner ? C’est souvent là qu’on repousse à demain. Pourtant, tu n’as pas besoin d’une journée parfaite. Juste d’un premier pas. Lace tes chaussures. Commence doucement. Une répétition après l’autre. Quand l’envie baisse, garde le cap et respecte ton rythme. Tu n’as pas besoin d’être le meilleur aujourd’hui. Tiens la promesse que tu t’es faite, puis reviens demain. La motivation peut te lancer. La discipline te fait continuer. La discipline bat la motivation.

- **Durée visée :** environ 35 à 45 secondes selon le débit et les pauses; estimation, pas une mesure audio.
- **État :** texte confirmé par l’utilisateur le 2026-10-04.
- **Étape actuelle :** deux extraits verbatim sont prêts pour une audition Edge TTS avec les voix françaises Rémy, Vivienne et Henri, profil `natural`. Le gestionnaire exige une approbation dans Track Content Desktop, où le projet est absent. L’import Dossiers disponible est global : `project/` (sept projets, productions comprises), `memory/index.md` et les historiques `work/tools-artifacts/` et `work/agent-script-runs/`. Une validation antérieure de ce flux a copié plus de 2 Go. L’utilisateur a autorisé tout ce périmètre. La commande CLI `dossiers import-preview` / `dossiers import-apply --confirm` réutilise le même importeur et garde les contrôles de fingerprint; les productions restent bloquées tant que les projets SQLite et leurs identités exactes manquent. La création ciblée native est suspendue pour les agents. Aucun texte n’a été transmis au service TTS et aucun import n’a été effectué.
- **Non commencé :** aucune audition audio, narration complète, légende minutée, image, illustration ou rendu HyperFrames n’a été généré.

## Progression narrative proposée (sans minutage)

| Ordre | Rôle narratif | Texte correspondant | État |
|---:|---|---|---|
| 1 | Hésitation avant l’entraînement | « Tu attends d’avoir envie de t’entraîner ? C’est souvent là qu’on repousse à demain. » | Brouillon à valider |
| 2 | Premier geste accessible | « Pourtant, tu n’as pas besoin d’une journée parfaite. Juste d’un premier pas. Lace tes chaussures. Commence doucement. » | Brouillon à valider |
| 3 | Persévérance à son rythme | « Une répétition après l’autre. Quand l’envie baisse, garde le cap et respecte ton rythme. » | Brouillon à valider |
| 4 | Engagement et conclusion | « Tu n’as pas besoin d’être le meilleur aujourd’hui. Tiens la promesse que tu t’es faite, puis reviens demain. La motivation peut te lancer. La discipline te fait continuer. La discipline bat la motivation. » | Brouillon à valider |

## Ressources et tâches

- Le texte a été confirmé par l’utilisateur; lancer l’audition après l’approbation du run dans Track Content Desktop.
- La confirmation du script est reçue; le précontrôle Edge TTS, du centre d’artefacts et des ressources est réussi, mais `audio.voice-audition` a été arrêté par la garde d’approbation du gestionnaire. Aucune génération ni écriture audio n’a commencé. Exécuter l’audition depuis Track Content Desktop après approbation; ne pas appeler directement le générateur pour contourner la garde.
- Le registre expose zéro projet Desktop. Le 2026-10-04, l’utilisateur a autorisé l’import complet : les sept dossiers sous `project/`, leurs fichiers de production, `memory/index.md`, `work/tools-artifacts/` et `work/agent-script-runs/`. Une exécution antérieure a copié plus de 2 Go. La CLI `dossiers import-preview <project-root>` fournit le résumé et les arguments d’application; `dossiers import-apply <project-root> <source-fingerprint> --confirm` revalide le contenu puis appelle le même importeur que l’interface. Les productions exigent d’abord les identités correspondantes dans SQLite Desktop et les titres/liens exacts. L’audit actuel signale aussi le conflit de nom CapCut du projet `00000003`; ne pas contourner ce conflit ni écrire directement dans SQLite. `desktop.project-dossier-create` reste suspendu pour les agents.
- Après validation de l’audio, préparer le minutage du texte et les légendes à partir de la narration effectivement validée.
- À cette étape, inventorier les illustrations existantes pertinentes, proposer les images à générer pour les passages qui en bénéficient, puis animer toute la vidéo avec HyperFrames.
- Si des clips image-vers-vidéo de 8 secondes sont retenus, préparer exactement 12 prompts image distincts par clip et un prompt vidéo correspondant; cette règle ne s’applique pas à une animation HyperFrames faite d’illustrations fixes.
- Insérer le rendu et les éléments finaux dans CapCut sur une nouvelle piste, en conservant intactes les pistes vidéo et d’effets existantes.
- Les plans de cabane documentés ne servent pas à illustrer le sport; ne pas les traiter comme des ressources sportives.
- Le nom Studio/CapCut est aligné sur le titre approuvé; préserver les identifiants et la liaison existants.

## Validation et progression

- **Critères proposés :** thème sportif compréhensible dès l’accroche; narration et images cohérentes; format 9:16; ancienne timeline préservée; titre exact identique dans Studio et CapCut.
- **État :** titre, thème sportif et texte de narration confirmés; extraits d’audition préparés; périmètre complet de l’import autorisé et commande CLI ajoutée. L’import n’a pas été lancé, car SQLite Desktop ne contient aucun des sept projets et le précontrôle de production dépend d’identités exactes. L’audition audio attend l’approbation Desktop. Aucun import ni média n’a été effectué.
- **Dernière mise à jour :** 2026-10-04
