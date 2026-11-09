# Ajout d’un script source dans Texte & audio — 6 novembre 2026

## Contexte

Ajout d’une narration d’environ une minute au projet « Les mots prennent le rythme », puis demande de l’utilisateur pour la voir dans le Studio.

## Symptôme observé

Le texte avait été ajouté à `project/00000015/texte-voix.md`, mais aucun script n’était visible dans la composition. Le `show` de la composition a confirmé une source de script vide (0 caractère) et 0 passage.

## Cause confirmée

J’ai interprété « dans le projet » comme un ajout au dossier canonique sans vérifier d’abord si l’utilisateur attendait une modification de la composition Studio. Ensuite, le binaire Desktop ouvert ne reconnaissait pas `editing-studio text-audio`; j’ai découvert seulement après plusieurs recherches que le code courant avait cette commande et qu’il fallait reconstruire le binaire. `cargo build --locked --offline --jobs 2 --bin track-content-desktop --target-dir .tmp/bookmarks-build-target` a fini en 9 min 57 s. Le temps disproportionné vient donc du mauvais choix initial de cible, puis de la compilation tardive.

## Résolution

Le script a été inscrit dans la source de script de la composition avec l’opération `set_script`, à la révision 147. Le contrôle `show` a relu les 607 caractères et la vue `text_audio_workbench` a été sélectionnée pour le projet. Le fichier de production reste le document de référence consultable.

## Prévention

Pour toute demande d’ajout de texte « dans le Studio » ou dans un projet déjà monté, commencer par `agent-control status` et une capture réelle pour identifier la vue et l’objet que l’utilisateur veut voir. Distinguer le script source de clips typographiques visibles dans **Montage vidéo**. Vérifier la composition avec `editing-studio timeline show` et la source avec `editing-studio text-audio show`. Réutiliser le binaire courant `native/track-content-desktop/.tmp/bookmarks-build-target/debug/track-content-desktop.exe` s’il existe et reconnaît les commandes; ne pas compiler avant ce précontrôle. `generate_clips_from_manual_script` crée les clips et passages, mais ses durées automatiques ne suffisent pas nécessairement à la durée demandée : recaler clips, passages et tokens ensemble, puis vérifier la durée avec `timeline show`. Finir en sélectionnant la vue correspondant à l’écran de l’utilisateur et par une capture post-écriture à taille normale. Si le binaire manque ou est incompatible, annoncer le délai avant reconstruction.

## Validation

Le registre projet a été audité avant les changements (15 dossiers, état synchronisé). Après écriture, `show` a renvoyé la révision 147, 607 caractères et le script complet. `agent-control studio` a confirmé `main_view: text_audio_workbench`, le même `project_id` et la timeline à la révision 147.

Contrôle visuel repris après le retour de l’utilisateur : la première capture live 1920 × 1028 montrait l’onglet latéral **Skills**; la commande `agent-control studio ... text_audio_workbench` ne change que la vue principale. La capture fournie ensuite par l’utilisateur montrait **Montage vidéo** et une timeline vide : la source du script n’était pas une piste de montage. Quatorze clips typographiques et leurs passages ont donc été générés, puis recalés à exactement 60 s dans la révision 149. `text-audio check` confirme la structure (0 erreur, 142 avertissements). La capture live finale en **Montage vidéo** montre les clips sur la timeline, la durée 1:00 et le texte du clip sélectionné dans l’inspecteur.

## Limites / risques

La capture finale montre encore l’aperçu central noir, bien que la timeline et l’inspecteur affichent les clips; le rendu visuel final et l’export restent à vérifier. Les timings sont estimés, sans voix, et les avertissements incluent des références d’animation à des clips absents. Aucun média audio ou vidéo n’a été ajouté.
