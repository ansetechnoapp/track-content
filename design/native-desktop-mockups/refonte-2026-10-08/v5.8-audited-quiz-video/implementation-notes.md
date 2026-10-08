# Quiz vidéo — studio de composition v5.8

## Sources observées

- Captures actuelles : [projet sans sélection](../observations/build-current/module-quiz-video-current-v58-empty.png) et [projet de diagnostic actif](../observations/build-current/module-quiz-video-current-v58-active.png), 1600 × 1000, même binaire natif `gui-diagnostics` SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`. [Manifeste consolidé](../observations/build-current/module-quiz-video-current-v58-manifest.json).
- Écran natif : `native/track-content-desktop/src/app/quiz_video_ui.rs::quiz_video_module_screen`.
- Modèle, valeurs par défaut, validation et neuf étapes : `native/track-content-desktop/src/quiz_video.rs`.
- Actions natives : `native/track-content-desktop/src/tool_catalog.rs` et `tools/agent-script-registry.mjs`.
- Ancienne maquette v5 : [état sans projet](../v5-focus-workspace/native/module-quiz-video.png).

Les deux captures ont été prises dans des profils locaux temporaires isolés. La capture active utilise la fixture diagnostique synthétique `gui-fixture` / `GUI-FIXTURE-DRAFT`, sans média réel. Le modèle charge son quiz par défaut Ghana / Mosaïque éclat; aucun champ n’a été modifié. Aucun précontrôle, rendu, sauvegarde de sortie, plan ou décision humaine n’a été créé. Le manifeste confirme que la révision de fixture reste intacte et que `actionParityTested` est faux.

## Écart à combler

L’ancienne maquette v5 ne montre que la garde « Choisis un projet natif ». Elle ne couvre pas l’éditeur réel que le code affiche dès qu’un projectId existe : choix de pays et de template, script, bonne réponse, durée, aperçu structurel, neuf objectifs de séquence, précontrôle, exports et actions HyperFrames. Une refonte du seul état vide laisserait l’essentiel de cette interface sans proposition.

## Proposition v5.8

![Studio Quiz vidéo actif](native/quiz-video-studio.png)

![Garde projet sans sélection](native/quiz-video-needs-project.png)

L’éditeur devient un studio en trois colonnes : brief éditorial à gauche, scène verticale et séquence au centre, état et sorties à droite. Le projet est un bandeau de contexte du shell. Les neuf étapes ne forment plus un tableau sous le formulaire; elles deviennent une carte de séquence dans le workspace d’aperçu. La garde sans projet a sa propre composition, centrée sur l’unique action qui peut débloquer le module.

L’aperçu reste textuel et structurel. Les couleurs visibles sont celles du template `Mosaïque éclat`; aucun drapeau, plan animé, vidéo ou artefact n’est simulé. Les valeurs préremplies proviennent du `Draft::default()` du code, et non d’une saisie faite pendant la capture.

## Correspondance code–capture–maquette

| Donnée ou commande | Fidélité conservée |
|---|---|
| Garde projetless | `Choisis un projet natif`, l’explication de sauvegarde liée au `projectId`, `Choisir un projet…` et l’avertissement qu’aucun résultat ne peut être enregistré sans projet. La maquette ne présente pas l’éditeur dans cet état. |
| Identité active | `projectId gui-fixture`, `draftId GUI-FIXTURE-DRAFT` et badge de fixture synthétique. Ces identifiants sont uniquement ceux du diagnostic. |
| Pays cible | Les choix disponibles sont Ghana, Sénégal et Nigeria; Ghana est sélectionné dans la fixture. Changer de pays réinitialise les valeurs depuis `Country`. |
| Templates | Mosaïque éclat, Scanner national et Scoreboard express; la fixture utilise Mosaïque éclat et son aide exacte sur la construction en tuiles/pop-in. |
| Script | Titre, accroche, question, trois options, sélection de la bonne réponse, explication et durée. Valeurs Ghana rendues depuis `Draft::for_country("ghana")`; modifications enregistrées automatiquement dans SQLite pour le projectId actif. |
| Aperçu | Question, options dans l’ordre, bonne réponse signalée comme cible finale, variante, durée, ratio 9:16 et 30 fps. Le code précise qu’il s’agit d’une hiérarchie structurelle et pas d’une vidéo animée. |
| Séquence | Neuf repères indexés, de « Fond sujet » à « Explication + CTA », leurs temps exacts et l’objectif de chaque étape. |
| Précontrôle | L’état par défaut est prêt : zéro blocage et zéro avertissement. L’action reste dérivée de `Draft::preflight`; les valeurs invalides doivent afficher les blocages/avertissements du modèle. |
| Copie et sauvegarde | `Copier le prompt`, `Copier le manifeste JSON`, `Copier le JSON de rendu v1` et `Enregistrer le manifeste et le prompt`. L’enregistrement est activé uniquement si le précontrôle est prêt. |
| Rendu natif | `Précontrôler un rendu Quiz vidéo` et `Rendre le quiz vidéo`; cliquer choisit l’action native et ouvre son formulaire partagé, sans lancer directement de tâche. Le lancement de rendu exige sa qualité et une confirmation Desktop après précontrôle. |
| Résultats | Les panneaux de preview vidéo et les cartes d’artefacts n’apparaissent qu’après un résultat réel. Aucun résultat n’est dessiné dans ces deux états initiaux. |

## États restant à capturer avant implémentation

Il faut auditer la saisie invalide avec blocages et avertissements, les changements de pays/template avec sauvegarde, les formulaires du précontrôle et du rendu, les qualités `preview`/`final`, les dépendances bloquées, la confirmation Desktop, progression/annulation/erreur, les sorties sauvegardées, la lecture MP4, les artefacts et l’historique. Ces états ne sont pas prouvés par les deux captures actuelles. Le shell natif Outils web reste en périmètre; les pages métier React `/tools` restent explicitement exclues.
