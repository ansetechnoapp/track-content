# Studio : parcours de production et outils synchronisés

Date : 11 novembre 2026. Statut : **diagnostic et proposition fonctionnelle provisoire**. Ce document ne constitue ni une maquette approuvée ni un contrat prêt à implémenter. Aucun code UI, média ou montage de production n'a été modifié pour cette étude.

## Besoin utilisateur

Les vues doivent permettre de se concentrer sur un aspect du travail tout en construisant le même montage. Le cas de départ est un script écrit, suivi d'une voix, puis de vidéos, images et B-roll. Le parcours doit également accepter des rushes, de l'audio ou de la musique comme point de départ.

Résultat recherché : savoir où commencer, reconnaître ce qui est déjà fait et poursuivre dans une autre vue sans ressaisir le script, refaire les passages ou transférer une deuxième timeline.

## Preuves et limites

- Les quatre captures fournies dans le chat montrent Texte, son sélecteur de source, Visuels du script et le menu de visibilité des vues. Elles ne portent pas une identité de build vérifiable.
- Texte affiche « Script manuel », « Synchro live active », un script vide et des pistes contenant déjà des textes graphiques et de la voix. Visuels du script affiche « Brouillon libre », zéro passage et une timeline dédiée déclarée indépendante avant transfert. Cela suffit à constater la coexistence de deux points de saisie et de deux représentations temporelles dans ces états, pas à conclure à une perte de données.
- `agent-control.mjs status` confirme une session Desktop vivante dans le Studio. La vue courante est Audio avec le modal TTS ouvert : elle diffère des captures. La demande de snapshot liée à cette session échoue avec « L’enregistrement de la capture a dépassé le délai ». Aucun clic ni changement de vue n'a été effectué pour l'étude. La correspondance visuelle avec le code courant reste non qualifiée.
- `src/app/editing_studio_editor_ui.rs`, branches TextAudioWorkshop et AudioWorkshop : les deux ateliers chargent `workspace.composition`. Montage vidéo utilise également cette composition. Leur base commune existe déjà.
- `src/editing_studio/script_visuals.rs::ScriptVisualDocument` : document révisionné séparé, avec brouillon, source, voix repère, passages, candidats et placements. `sync_script_visual_document_with_composition` importe le script et les passages liés; une fonction de synchronisation inverse existe aussi. La présence de fonctions de synchronisation ne prouve pas un partage continu de toutes les modifications.
- `src/app/editing_studio_script_visuals_ui.rs` expose le bac à sable, ses sauvegardes et les opérations de transfert. `src/app/editing_studio_text_audio_ui.rs` expose la source manuelle ou les pistes texte et la mention générale « Synchro live active ».
- Les actions « Illustrer » / « Illustrer ce passage » dans Texte sont des entrées vers Visuels du script avec le contexte du passage; elles ne constituent pas, à elles seules, une génération d'image ni une insertion dans le montage.
- L'incident documenté le 6 novembre (`memory/2026-11-06/studio-text-audio-script-source-delay.md`) confirme une ambiguïté déjà rencontrée entre script source et clips typographiques visibles.

## Diagnostic

Le problème combine un vocabulaire ambigu, des frontières de données peu visibles et un parcours sans point d'entrée évident. Une nouvelle disposition des panneaux ne suffirait pas.

« Texte » recouvre actuellement plusieurs intentions : rédiger la narration, lire des paroles synchronisées, gérer des sous-titres et composer des textes graphiques. Un titre court affiché à l'écran ne représente pas nécessairement la phrase prononcée. L'ensemble des pistes texte ne doit donc pas devenir par défaut le script de narration.

Le bac à sable Visuels a une utilité pour comparer des idées sans affecter le montage. Il devient un obstacle lorsqu'il se présente comme une étape obligatoire entre le script et le montage. Les candidats, recherches et notes peuvent garder leur propre persistance; les clips acceptés doivent appartenir à la séquence active.

## Modèle fonctionnel proposé

Conserver l'identité canonique du projet et la composition existante. Dans un projet pouvant contenir plusieurs compositions, la synchronisation concerne **la même composition active**, pas tous les montages indistinctement.

| Élément | Rôle et autorité proposée |
| --- | --- |
| Script de narration | Texte que l'on souhaite faire prononcer; blocs éditoriaux identifiés, sans obligation d'affichage à l'écran. |
| Voix et prises | Fichiers audio, prises choisies et clips réellement montés. La durée réelle vient du média et de ses coupes. |
| Transcription / alignement | Paroles et temps issus de l'audio. Aligner un script connu et transcrire une parole sont deux opérations distinctes. |
| Sous-titres | Objets éditables dérivés des paroles retenues et de leurs temps dans le montage; corrections possibles sans réécrire le script. |
| Titres et motion design | Objets graphiques explicites, librement associés à un passage. Coller une narration ne doit pas automatiquement l'afficher. |
| Recherche visuelle | Candidats, intentions et variantes associés aux passages; un candidat n'est pas encore un clip. |
| Séquence active | Autorité pour les pistes, clips, coupes, temps de montage, effets et lecture finale. Les ateliers en montrent des vues adaptées. |

Les liens doivent survivre au déplacement d'un clip et à une correction de texte : utiliser les identifiants de passage, clip et média, avec révisions et conversion entre temps source et temps du montage. Une simple égalité de texte ou de timecode ne suffit pas.

## Parcours script → voix → visuels

Les intitulés et actions ci-dessous sont **proposés**, pas des commandes disponibles promises à l'utilisateur.

1. **Commencer par un script.** Écrire ou importer la narration dans le contexte de la composition. Découper en blocs de sens révisables. Avant l'audio, afficher « durée estimée » ou « non calé »; le découpage éditorial ne constitue pas un alignement réel.
2. **Préparer la voix.** Depuis les blocs, ouvrir l'atelier Audio pour enregistrer, importer ou générer la voix selon les outils existants. Les essais restent des prises candidates; seule la prise retenue rejoint le montage. Choisir explicitement la portée : tout le script ou certains blocs.
3. **Caler les passages.** Aligner le texte connu sur la voix ou transcrire l'enregistrement, puis contrôler les correspondances. Montrer les passages sans correspondance et les timings approximatifs. La vue Texte et la vue Audio doivent pointer vers les mêmes clips et repères de montage.
4. **Illustrer les passages.** Ouvrir la recherche visuelle sur le passage courant, avec sa voix et sa plage de montage. Comparer des candidats. L'insertion retenue crée une modification annulable dans la composition active, visible immédiatement en Montage et Timeline; elle ne demande pas de recopier le script.
5. **Finir le montage.** Régler les coupes, recadrages, transitions, titres, musique et effets sonores. Produire les sous-titres depuis la parole montée; toute modification ultérieure marque les dérivés concernés à revoir. Revoir puis exporter le montage commun.

Ce parcours fournit un ordre conseillé pour ce cas; il ne verrouille pas les ateliers tant que l'étape précédente est incomplète.

## Autres points d'entrée

| Matériau disponible | Début pertinent | Suite possible |
| --- | --- | --- |
| Voix enregistrée / podcast | Audio : écouter, choisir et monter les prises | Transcription, passages, illustration et sous-titres |
| Rushes parlés | Montage : importer et sélectionner les prises | Transcription pour dérushage, montage texte, B-roll et mix |
| Musique / montage d'ambiance | Montage ou Audio : poser la structure rythmique | Sélection et calage des plans; script facultatif |
| Texte graphique / motion design | Texte : composer les objets à l'écran | Animation et son; narration facultative |

L'accueil de travail doit distinguer « commencer avec… » et « reprendre le montage existant ». Ouvrir un atelier ne doit jamais créer silencieusement une deuxième composition.

## Rôle proposé des vues actuelles

| Vue | Tâche principale | Continuité attendue |
| --- | --- | --- |
| Texte | Distinguer narration, transcription, sous-titres et textes graphiques | Même passage et même plage de montage; panneaux adaptés au type de texte |
| Audio | Voix, nettoyage, prises, musique, effets et mix | Même séquence et mêmes clips audio; pas de nouvel écran Voix séparé |
| Visuels du script | Trouver, comparer et insérer l'illustration d'un passage | Script lié par défaut; recherche utilisable sans narration; brouillon isolé clairement volontaire |
| Montage vidéo | Construire et ajuster l'ensemble audiovisuel | Séquence active commune |
| Timeline | Édition temporelle détaillée | Autre disposition de la même séquence; ne constitue pas une phase de production supplémentaire |
| Frame sélectionnée / Lecture vidéo | Revue d'image et de résultat | Contexte du montage ou du rendu explicite; rendu potentiellement ancien signalé |

Le curseur et la sélection portent sur le contexte partagé; un zoom ou un filtre de pistes peut rester propre à un atelier. Un zoom audio fin ne doit pas imposer son échelle à la recherche visuelle. Changer de vue ne doit pas arrêter un travail de fond ni déclencher un export.

## Règles de changement et récupération

- **Texte corrigé après production de la voix :** conserver l'audio existant, marquer les blocs concernés « voix à actualiser ». Proposer la reprise de ces blocs et un aperçu des conséquences. Corriger une phrase écrite ne modifie pas physiquement un enregistrement.
- **Prise plus longue ou plus courte :** distinguer le recalage des objets liés et le décalage des clips suivants. Montrer la plage et les objets affectés avant application; respecter les éléments verrouillés. Un déplacement synchronisé ne signifie pas étirer automatiquement tous les médias.
- **Coupe ou vitesse modifiée :** recalculer les correspondances source/montage; signaler un alignement devenu invalide. Ne pas conserver des timecodes présentés comme exacts sans contrôle.
- **Candidat visuel rejeté :** il reste dans la recherche sans produire de clip. Remplacer un visuel monté conserve un historique annulable.
- **Brouillons historiques divergents :** préserver les deux versions, montrer la comparaison et le choix de source. Aucun écrasement automatique au changement d'onglet.
- **Traitement asynchrone terminé après changement de composition :** rattacher le résultat à son contexte d'origine; ne pas l'insérer dans la composition désormais active.
- **Une opération traverse plusieurs vues :** un même résultat éditorial doit pouvoir être annulé de façon cohérente; les sauvegardes de recherche et l'historique du montage peuvent rester distincts si leur portée est visible.

Les statuts utiles sont concrets : « script enregistré », « voix manquante », « calage estimé », « voix alignée », « illustration manquante », « à revoir après modification ». Remplacer la promesse globale « Synchro live active » par l'état de la liaison réellement contrôlée.

## Comparaison aux logiciels cités

Sources officielles consultées le 11 novembre 2026. Les principes ci-dessous orientent la proposition; ils ne démontrent pas des capacités déjà livrées dans Track Content.

- **Premiere :** les espaces de travail organisent des panneaux; l'édition textuelle utilise la transcription pour modifier une séquence. Séparer ce texte des sous-titres et d'un scénario à faire enregistrer. [Espaces de travail](https://helpx.adobe.com/au/premiere/desktop/get-started/tour-the-workspace/what-are-workspaces.html), [édition textuelle](https://helpx.adobe.com/premiere/desktop/edit-projects/edit-video-using-text-based-editing/overview-of-text-based-editing.html).
- **Resolve / Fairlight :** retenir la continuité entre montage image et travail sonore dans un même environnement et une même timeline. C'est la référence la plus proche pour les ateliers synchronisés. [Fairlight](https://www.blackmagicdesign.com/products/davinciresolve/fairlight), [guide débutant Resolve 18, référence historique](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-18-Beginners-Guide.pdf).
- **Audition :** distinguer le fichier audio traité et son assemblage multipiste non destructif. Le curseur peut être synchronisé entre les éditeurs sans rendre leurs objets identiques. [Éditeurs et navigation](https://helpx.adobe.com/nz/audition/desktop/workspace-and-setup/viewing-zooming-navigating-audio.html).
- **CapCut :** retenir l'entrée assistée depuis un script et l'accès direct aux sous-titres. La page de génération ne prouve pas un lien bidirectionnel durable entre scénario et tous les clips après génération. [Script vers vidéo](https://www.capcut.com/resource/script-to-video-ai), [reconnaissance des sous-titres](https://www.capcut.com/help/how-to-recognise-subtitles).

## Ordre de correction proposé

1. **Contrats et vocabulaire :** nommer les types de texte, la composition active, les liens, les statuts et les effets d'une modification. Cartographier ce qui est déjà commun et ce qui est dupliqué avant toute migration.
2. **Tranche de bout en bout :** un court script, une prise de voix retenue, ses passages alignés et deux visuels dans la composition partagée; accès direct d'un atelier au suivant. Préserver les brouillons historiques.
3. **Continuité des ateliers :** curseur, sélection, plages et actions d'insertion communes; recherche visuelle directement liée à la composition; variantes isolées optionnelles et explicites.
4. **Révisions et reprises :** correction du texte, changement de prise/durée, déplacement, coupe, vitesse, annulation et résultats tardifs.
5. **Présentation de chaque atelier :** maquettes rendues et comparées au build correspondant, puis implémentation progressive. Ne pas engager une refonte cosmétique globale avant de qualifier le parcours commun.

## Critères d'acceptation futurs

Ces scénarios sont à exécuter après conception et implémentation; ils ne sont pas des tests déjà passés.

- Partir d'un script sans devoir créer des clips graphiques pour le rendre utilisable par Audio et Visuels.
- Passer Texte → Audio → Visuels → Montage et retrouver composition, passage et position; aucun second script vide proposé par défaut.
- Retrouver immédiatement dans Montage un visuel accepté dans l'atelier de recherche, puis annuler cette insertion sans perdre ses candidats.
- Modifier une phrase et voir exactement quelle voix, quels sous-titres et quels visuels demandent une revue; aucun remplacement silencieux.
- Monter un podcast ou un clip musical sans étape de script imposée.
- Reprendre un ancien document Visuels sans perte de brouillon, placement ou reçu de transfert.
- Changer de composition pendant une génération : le résultat reste rattaché à l'origine.
- Vérifier séparément persistance, historique, lecture réelle et export. Un état API ou une capture egui ne prouve pas le rendu vidéo.

La prochaine preuve visuelle nécessaire est une capture réussie du build identifié dans les états Texte, Audio et Visuels, avec la même composition. Les maquettes et la revue de fidélité restent à réaliser avant tout changement de l'UI Rust.
