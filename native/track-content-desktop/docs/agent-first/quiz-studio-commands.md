# Commandes Quiz Studio

Ces commandes pilotent le même profil Desktop et les mêmes compositions SQLite que l’interface.

## Démarrer et piloter la fenêtre

    node native/track-content-desktop/agent-control.mjs start
    node native/track-content-desktop/agent-control.mjs status
    node native/track-content-desktop/agent-control.mjs studio <project-id> montage_video
    node native/track-content-desktop/agent-control.mjs refresh
    node native/track-content-desktop/agent-control.mjs snapshot

Pour ouvrir une instance isolée, passe un chemin absolu qui finit par TrackContent/Desktop à chaque appel :

    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop start

start montre la fenêtre et attend l’enregistrement de sa session live. La commande renvoie son PID et son session_id. `input` envoie ensuite une action à la fenêtre; les coordonnées sont celles du dernier snapshot et la commande dérive la destination attendue du contexte actif avant d’envoyer l’action. Les gestes souris, clavier et défilement vertical sont disponibles :

    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop input click 540 300
    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop input pointer down 540 300
    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop input pointer move 650 420
    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop input pointer up 650 420
    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop input text "Quel pays correspond à ce drapeau ?"
    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop input key ENTER
    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop input scroll 900 680 -420

## Compatibilité avec les anciennes compositions QuizClip

Cette API fermée reste disponible pour ouvrir et modifier les projets hérités. Pour toute nouvelle scène, utiliser les macros TemplateManifest documentées plus bas : elles créent des clips natifs ordinaires.

Crée d’abord une composition au ratio exact 9:16 ou 16:9 avec editing-studio timeline create, puis lis sa révision avec editing-studio timeline show. La composition 16:9 utilise le split-screen paysage; les ratios carrés ou autres ratios sont refusés. Les mutations exigent un project_id, un composition_id et la révision attendue; elles sont sauvegardées en une seule transaction et refusent une révision périmée.

Pour appliquer le JSON au profil local sans ouvrir Desktop :

    node native/track-content-desktop/agent-control.mjs --data-dir C:/temp/quiz-ghana/TrackContent/Desktop quiz-apply C:/temp/ghana-quiz.json

editing-studio quiz apply accepte une liste operations composée de add, update, delete et unpack. Update peut modifier le brouillon, le départ, la piste, la durée, le CTA, les couleurs et l’image d’indice. Une opération add sans track_id crée une piste Quiz dédiée. La durée est bornée silencieusement à 5–15 secondes. L’indice reste procédural en CSS; clue_asset_id accepte une image déjà importée dans la composition.

Exemple de composition Ghana à 00:08 :

    {
      "project_id": "quiz-gh-test",
      "composition_id": "composition-id-from-timeline-show",
      "expected_revision": 1,
      "operations": [
        {
          "action": "add",
          "clip_id": "quiz-ghana",
          "start_us": 8000000,
          "cta_text": "Tu avais bon ? Commente A, B ou C",
          "draft": {
            "version": 1,
            "templateId": "africa-flags-scanner",
            "countryId": "ghana",
            "title": "Quiz drapeaux d’Afrique · Ghana",
            "hook": "Tu reconnais ce drapeau ?",
            "question": "Quel pays correspond à ce drapeau ?",
            "options": ["Ghana", "Éthiopie", "Sénégal"],
            "correctIndex": 0,
            "explanation": "Le Ghana se reconnaît à ses bandes rouge, jaune et verte, avec une étoile noire.",
            "durationSeconds": 9,
            "updatedAt": "2026-11-15T00:00:00.000Z"
          }
        }
      ]
    }

La même commande met à jour le brouillon et le CTA, retire ou affecte une image d’indice, supprime le clip, ou le décompose en textes, calques CSS/image, keyframes et groupe de calques. Relis la composition après chaque sauvegarde pour récupérer la nouvelle révision avant une mutation suivante.

## Cas de validation joué dans Desktop

Le cas Ghana/Sénégal a aussi été exécuté dans l’interface avec un profil isolé. Les identifiants, révisions, parcours et captures prises dans la fenêtre sont archivés dans [`quiz-template-studio-2026-11-15/pratique-ghana`](../../../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/README.md). La session a validé l’insertion par galerie en portrait et en paysage, l’édition du CTA, le preset Sénégal, le déplacement d’un clip Quiz et le défilement de l’Inspecteur. L’opération métier `unpack` a été exécutée sur une composition de contrôle puis vérifiée en lecture seule : 16 `TextClip`, 88 keyframes et un groupe lié. Le clic UI de cette commande, le scrubbing image par image, la lecture dans le lecteur de timeline, l’export final pleine définition et le rendu HyperFrames de bout en bout restent à valider. Les prévisualisations Pixi ciblées de 9 s sont terminées en 16:9 et en 9:16; l’aperçu historique Montage vidéo reste noir sans source vidéo.

## Insérer une macro de template composée de clips natifs

Le catalogue déclaratif courant est consultable sans modifier la composition :

    node native/track-content-desktop/agent-control.mjs template-list

`editing-studio template apply <request.json>` applique une recette `TemplateManifest` en une transaction avec contrôle de `expected_revision`. L’opération crée des `TextClip`, `ImageClip`, `VideoClip` ou `AudioClip` ordinaires, les regroupe et enregistre leurs rôles, paramètres et pistes sur la composition. Les recettes intégrées couvrent les gabarits quiz et titre (`quiz-scanner-dynamic`, `title-card-basic`) et les scènes motion décomposables (`tech-terminal-punch`, `agent-tree-minimal`, `product-tilt-sphere`, `neural-metric-explainer`, `epic-chronology-glow`).

Outre les champs de base, la demande accepte trois options :

- `component_track` (nom d’une piste sémantique, hors `V_Fond`) pose une seule brique du gabarit au lieu de la scène entière ; il accepte alors `target_track_id` pour viser une piste existante et la réponse rend `created_clip_ids`.
- `target_track_id` (avec `component_track`) identifie la piste de destination ; absent, la brique crée sa propre piste.
- `transparent_background: true` masque la piste `V_Fond` de la scène complète posée, pour la lire en superposition sur un rush.

`editing-studio template list` expose `decomposable_components` (les pistes posables brique par brique) pour chaque manifeste, y compris personnalisé.


Exemple de demande pour un quiz généraliste :

    {
      "project_id": "project-id",
      "composition_id": "composition-id-from-timeline-show",
      "expected_revision": 3,
      "template_id": "quiz-scanner-dynamic",
      "start_us": 8000000,
      "parameters": {
        "subject": "Culture générale",
        "question": "Quelle planète est surnommée la planète rouge ?",
        "options": ["Mars", "Vénus", "Jupiter", "Mercure"],
        "correctIndex": 0,
        "explanation": "Les oxydes de fer donnent à Mars sa teinte rougeâtre.",
        "accentColor": "#F8C84E",
        "durationSeconds": 9,
        "ctaText": "Tu avais bon ? Écris ta réponse en commentaire."
      }
    }

Laisser `clueImage` absent ou `null` pour ne pas ajouter d’image; une valeur doit être l’identifiant d’une image déjà présente dans la composition. `correctIndex` commence à zéro. Après la sauvegarde, relire la composition pour obtenir sa nouvelle révision. Pour mettre à jour une instance, réutiliser son `instance_id` retourné et fournir la révision courante; seuls le même template et la même version peuvent être mis à jour.

Cette commande crée les clips natifs et ne produit pas de rendu final. Le runner HyperFrames de composition exporte actuellement la composition complète en H.264; il ne fournit pas encore de rendu alpha « Render in Place » par groupe.
