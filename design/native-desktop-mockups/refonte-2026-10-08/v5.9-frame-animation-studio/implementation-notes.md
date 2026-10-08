# Animation des captures CapCut — audit et proposition v5.9

## Sources observées

- Captures du build natif courant, 8 octobre 2026, 1600 × 1000, exécutable `gui-diagnostics`, SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd` : [sans projet](../observations/build-current/module-frame-animation-current-v59-empty.png), [projet synthétique actif avec le panneau Contexte visible](../observations/build-current/module-frame-animation-current-v59-active.png) et [même fixture, panneau Contexte replié](../observations/build-current/module-frame-animation-current-v59-active-context-hidden.png). Voir le [manifeste des trois états](../observations/build-current/module-frame-animation-current-v59-manifest.json).
- Code écran : `native/track-content-desktop/src/app/frame_animation_ui.rs`, notamment `sync_frame_animation_inputs`, `frame_animation_module_screen` et `render_frame_animation_result`.
- Valeurs par défaut et validation des templates : `native/track-content-desktop/src/frame_animation.rs`.
- Titres et commandes : `native/track-content-desktop/src/tool_catalog.rs` et `tools/agent-script-registry.mjs`.
- Ancienne proposition projectless, conservée comme comparaison : [v5](../v5-focus-workspace/native/module-frame-animation.png).

Les captures utilisent un profil temporaire isolé. L’état actif est exclusivement `gui-fixture` / `GUI-FIXTURE-DRAFT`, avec le titre synthétique `Diagnostic natif — fixture synthétique`, sans médias. Pour l’image de contexte replié, seule la préférence `desktop_layout_v1.context_visible` de ce profil temporaire a été changée. Le manifeste de capture confirme une révision de fixture inchangée; aucun plan, run, résultat, précontrôle, rendu, insertion ou décision humaine n’a été créé. `actionParityTested` reste faux.

## Code comparé à la capture

| État / contrôle | Observation et comportement du code |
|---|---|
| Projet absent | `projectId : aucun`, `draftId : aucune liaison`, avertissement sur l’unicité du draft et l’égalité exacte des titres, bouton `Changer le projet actif…`. `frame_animation_module_screen` masque le formulaire tant que le projet actif ne correspond pas exactement à son draft et à son titre CapCut. |
| Fixture active | `projectId gui-fixture`, `draftId GUI-FIXTURE-DRAFT`; le titre Studio égale le titre CapCut. Aucun rapport d’inspection n’est chargé. La fixture ne contient aucune vidéo. |
| Capture | Mode initial `single` / `Une vidéo`, densité `auto` / `Auto · 2 images/s`, durée de sortie `5` secondes, extraction audio décochée. Le nombre manuel n’apparaît qu’en densité `Manuelle · 30–150`, avec une plage de 30 à 150 captures. |
| Sources | Avec un rapport absent, l’écran affiche `Aucun rapport chargé.` et `Inspecter le brouillon CapCut`. Le code ne sélectionne jamais implicitement les médias. Les sélecteurs, blocages, avertissements et boutons Tout sélectionner / Tout désélectionner n’apparaissent qu’après le chargement d’un rapport. |
| Templates | Six valeurs sont disponibles; `Flipbook rapide` est sélectionné par défaut. Son nom, layout `flipbook`, ordre `chronological`, intensité `0.8`, mouvement `none`, transition `cut`, fond `#09090b`, accent `#f8fafc`, espacement `0` et `12` images fortes correspondent à `FrameAnimationTemplate::builtins()`. |
| Réglages conditionnels | Les choix des menus restent repliés dans la maquette : layouts `flipbook`, `photo-montage`, `collage`, `filmstrip`, `cards`, `grid`; ordre `chronological`, `reverse`, `ping-pong`; mouvement `none`, `zoom-in`, `zoom-out`, `pan`; transition `cut`, `crossfade`, `flash`, `slide`. Leurs valeurs complètes figurent dans le modèle. |
| Import/export de templates | Chemins initialement vides, champs et commandes `Importer et enregistrer` et `Exporter JSON` conservés. Le chemin export par défaut est déduit par le code; erreurs de fichier, écrasement et sauvegarde SQLite ne sont pas simulés. |
| Estimation et sortie | Aucun média sélectionné donne `0,0 s` de timeline visible. En densité automatique, le minimum codé de 30 donne `30 capture(s) prévues`; la sortie initiale vaut `5 s`. Le titre de piste est `Animation des captures` et la position `Fin du montage`. Le timecode manuel reste conditionnel au choix `Timecode manuel`. |
| Précontrôle et résultats | `preflight`, session, rendus, captures consultables, reçu d’insertion et rapport complet sont absents dans cette fixture. Ils n’ont donc aucun contenu fictif dans la proposition. L’état `Non lancé` de la maquette explicite le `None` initial du code; les aperçus JPEG n’apparaissent qu’après capture. |
| Commandes natives | Cinq ID enregistrés et leurs titres exacts : `capcut.frame-animation-inspect`, `...-preflight`, `...-capture`, `...-render`, `...-insert`. Le clic ouvre le formulaire partagé; les rendus et écritures attendent une confirmation Desktop. Aucun clic n’a été simulé. |
| État natif | Le catalogue qualifie encore l’adaptateur de partiel et indique la validation GUI/paquet à finir. La maquette garde ce statut dans son pied de page, en le résumant; elle ne transforme pas un test synthétique du runner en validation GUI. |

La capture active avec le panneau Contexte visible montre que les quatre premières commandes ou leur contenu ne tiennent pas dans l’espace central : `Rendre l’animation MP4 des captures` est masqué hors de la zone disponible. La capture avec le panneau replié confirme que la ligne d’actions déborde encore au bord droit. Le registre du build renvoie pourtant les cinq ID. Cette différence est donc décrite comme un défaut de visibilité/layout; les cinq commandes sont visibles, dans le bon ordre, dans la nouvelle bande de workflow.

## Proposition v5.9 et revue de l’image

![Studio actif](native/frame-animation-active.png)

![Garde projectless](native/frame-animation-needs-project.png)

L’état actif occupe trois zones de travail distinctes : sources/cadence, bibliothèque de templates/réglages et destination/contrôle. L’information du dock Contexte est déplacée dans l’en-tête, avec projectId, draftId, égalité de titre et indication synthétique; les actions sont ordonnées dans une bande dédiée. La garde projectless reçoit une composition séparée avec la règle exacte et son action de navigation. La direction sombre s’aligne sur la capture native fournie par l’utilisateur; le build diagnostique, réglé en thème Automatique, se capture en clair.

Revue image–code–capture effectuée :

- toutes les valeurs de la fixture, les six templates, les paramètres par défaut, la sortie, les cinq commandes et le statut natif visibles sont reliés à la source ou au registre;
- aucune miniature vidéo, séance, progression, erreur, export réussi ou piste ajoutée n’est dessinée;
- l’état sans projet garde l’avertissement d’identité et `Changer le projet actif…`;
- le template par défaut, les champs chemin vides et le minimum de 30 captures sont visibles sans inventer un média;
- le formulaire est sensiblement réorganisé par rapport à la pile egui et à l’ancienne v5; les textes ne se superposent plus et les cinq commandes sont entièrement dans le viewport;
- les variations des menus fermés, densité manuelle/batch, sélection de sources, blocages du précontrôle, session/rendu, progression/annulation/erreur, copie d’artefacts, import/export en erreur et insertion réussie restent conditionnelles et ne sont pas représentées dans ces deux images.

Le générateur déterministe [generate_frame_animation_v59.py](generate_frame_animation_v59.py) compose du texte net et des contrôles schématiques; il ne modifie pas l’application. Aucun code Rust ou React n’a été modifié.

## États restant à auditer avant toute implémentation

Capturer ensuite les sources réelles après inspection; les trois modes et la densité manuelle; les variantes de template et persistance personnalisée; import/export JSON; précontrôle prêt et bloqué; session de captures et aperçus JPEG; rendu MP4 réussi/échoué/progressif; reprise d’une session; insertion avec garde CapCut fermé; reçu, vérification des miroirs, rapport et historique; copie/lecture des artefacts. Aucun de ces états n’est prouvé ici. La refonte native globale reste en cours; les pages métier React `/tools` restent explicitement hors périmètre.
