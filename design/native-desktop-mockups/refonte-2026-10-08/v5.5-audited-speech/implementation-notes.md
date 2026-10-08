# Paroles et transcription — audit et proposition v5.5

## Sources et preuve de rendu

- Capture du build actuel : [module-speech-current-v54.png](../observations/build-current/module-speech-current-v54.png), 1600 × 1000, exécutable `gui-diagnostics`, SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`. [Manifeste vérifié](../observations/build-current/module-speech-current-v54-manifest.json).
- Écran : `native/track-content-desktop/src/app/speech_ui.rs::speech_module_screen`.
- Modèle de revue : `native/track-content-desktop/src/speech.rs::ReviewRequest::empty`, `ReviewRequest::preflight` et `separation_ranges`.
- Proposition de galerie antérieure : `v5-focus-workspace/native/module-speech.png`.

La capture vient du même build à fixture isolée. Aucun projet, lien CapCut, média ou rapport n’est actif; les données de fixture n’ont pas changé. Aucune action n’a été exécutée et `actionParityTested` est faux. Le thème Auto natif apparaît clair; la maquette propose une direction sombre avec accent vert déjà utilisée dans les explorations natives, sans prétendre montrer le rendu egui final.

## Contrôles et états vérifiés

Le contexte est `projectId : aucun` et `draftId : aucune liaison`; `Changer le projet actif…` mène à Projets. La liste `Vidéos du projet CapCut lié · 0` ne contient aucune source. `Actualiser les vidéos CapCut liées` reste activé; son aide précise qu’aucune vidéo externe n’est acceptée. Le chemin de copie locale est `pas encore créée`.

La sensibilité initiale est `normal`; `Conserver les segments ambigus` et `Fusionner les silences courts` sont cochés. `Précontrôler l’analyse` et `Préparer le lancement de l’analyse` sont désactivés faute de source sélectionnée. `Importer une analyse JSON…` reste disponible. L’import reste distinct de l’analyse locale.

La revue vide affiche `Précontrôle bloquant`, `0.000 s`, zéro segment à retirer/à conserver, zéro durée préparée et les six blocages :

1. `Le projet actif, le brouillon lié ou sa révision ne correspond pas au contexte importé.`
2. `Un projectId natif explicite de 150 caractères maximum est obligatoire.`
3. `Un draftId CapCut lié au projet, limité à 200 caractères, est obligatoire.`
4. `La révision attendue doit être positive.`
5. `La durée de la source doit être comprise entre 0 et 86 400 secondes.`
6. `Le fichier vidéo source doit exister, rester accessible et son chemin ne pas dépasser 32 768 caractères.`

L’empreinte est `SHA-256 source : absente`. Le rapport rappelle qu’une empreinte fournie sera recalculée et que la revue n’écrit jamais dans le brouillon CapCut. Le message d’avertissement d’origine reste visible. Le tableau n’a aucun segment; aucun mot, horodatage, score, image ou décision n’est inventé. La zone `Contexte visuel du segment` demande de choisir `Voir` dans le tableau pour afficher l’image liée.

Les commandes `Copier le rapport JSON`, `Copier le plan Markdown`, `Télécharger le rapport de revue…`, `Copier la demande CLI JSON` et `Enregistrer la demande CLI…` sont actives. `Enregistrer la revue dans Opérations et résultats` est désactivé faute de précontrôle valide et de contexte. `Préparer la copie et le précontrôle CapCut` est désactivé : la liaison exacte, la revue valide, l’analyse récente, le mediaId et son SHA-256 sont requis.

## Écart de la galerie v5

La première proposition avait déjà déplacé le contenu dans un canvas sombre, mais conservait l’ordre vertical du code : contexte, commandes, sources, réglages, précontrôle, exports et séparation. La lecture restait une longue pile d’étapes et la liste d’erreurs occupait une carte pleine largeur. La capture actuelle confirme cette même séquence. Pour répondre à la demande d’une refonte réelle, v5.5 donne des rôles visuels distincts aux sources, à la file de revue et à l’inspection latérale.

## Proposition v5.5

![Source, revue centrale et inspecteur d’état](native/speech-review-desk.png)

- **À gauche, origine des médias** : contexte projet, inventaire CapCut et état de la copie locale.
- **Au centre, revue** : commandes d’analyse/import, réglages de revue, recherche et tableau vide. Le contexte visuel reste une zone séparée.
- **À droite, inspection et actions** : précontrôle bloquant et messages complets, empreinte, export de revue/demande CLI et garde de copie CapCut.

Cette composition permet de voir en même temps l’origine, la décision et les garde-fous. Les six blocages ne sont pas condensés en un indicateur vague; aucune étape n’est rendue disponible artificiellement.

## États restant à examiner avant implémentation

La capture ne couvre pas l’actualisation de sources, une vidéo sélectionnée, les reçus de précontrôle moteur, les résultats de transcription, la modification/recherche/suppression d’un segment, le contexte visuel réel, l’import JSON, la sauvegarde de revue, ni l’exécution de séparation sur une copie. Les états de chargement/erreur, notices et raccourcis allowlistés doivent également être comparés. Les détails de la table et le panneau bas sont plus longs que la vue initiale.

Le shell natif « Outils web », sa WebView2 et ses docks restent dans le périmètre. Les pages métier React `/tools` sont expressément laissées de côté.
