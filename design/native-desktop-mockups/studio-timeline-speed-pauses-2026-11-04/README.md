# Vitesse vidéo et coupe des pauses dans Timeline — implémentation — 4 novembre 2026

Cette proposition ajoute les réglages au panneau **Inspecteur** déjà présent dans **Timeline**. Elle préserve le but de **Texte & audio** : animer et présenter le texte à l’écran.

## Preuve de départ

- `baseline/timeline-live.png` est une capture de l’instance Desktop réellement ouverte, projet **Expérience avec une bouteille Mirinda**, composition **Exercice Texte et audio - Mirinda**, vue **Timeline**, résolution 1 920 × 1 028, `pixels_per_point = 1`.
- Dans la capture live, l’Inspecteur est fermé. La timeline montre une vidéo d’environ 31,8 s et la voix `exp_mirinda.mp3` qui s’étend jusqu’à environ 80,7 s. L’aperçu affiche une erreur de chargement de la source après 15 s.
- Le code ouvre le panneau **Inspecteur** depuis **Panneaux**. `editing_studio_rush_ui.rs::video_inspector` possède déjà les bornes et transformations de la vidéo; `editing_studio_composition_ui.rs::edit_selected_audio` possède les réglages du son.
- La fonction `TimelineEdit::SetPlaybackRate` existe dans le modèle, mais aucun contrôle de vitesse ne la rend utilisable dans l’interface observée.

## Comportement implémenté

### Vitesse d’un clip vidéo

- Exposer **Vitesse** dans l’Inspecteur vidéo, près des bornes temporelles. Ce réglage concerne le clip vidéo sélectionné; il ne change pas la vitesse d’une piste voix séparée.
- Accepter 0,25× à 4×, avec champ numérique et raccourcis 0,5×, 1×, 1,5× et 2×. Les préréglages s’appliquent immédiatement; la saisie s’applique quand on quitte le champ. La durée se recalcule; les séquences narratives se recalent avec le clip. Une piste verrouillée ou un montage en lecture seule bloque la modification. **Annuler** restaure le changement.
- Afficher la nouvelle durée sur la timeline avant application. Dans une séquence narrative, les plans suivants se recalent selon le nouveau minutage; les clips libres restent à leur temps courant. Le son intégré suit la vidéo; une piste audio séparée reste indépendante.
- Avertir que HyperFrames refuse actuellement l’export à vitesse variable. La modification de vitesse ne transforme pas le fichier source.

### Détecter les pauses

- Dans **Timeline** et **Montage vidéo**, sur un clip audio ou une vidéo qui contient une piste son, le bouton **Analyser les pauses** lance FFmpeg en local et propose les intervalles silencieux. Il apparaît en tête de l’Inspecteur pour l’audio; pour une vidéo, il suit le réglage **Vitesse** afin que celui-ci reste visible sans défilement. L’analyse est liée à la source et au montage sélectionnés.
- Valeurs de départ proposées, modifiables avant analyse : seuil −36 dB, durée minimale 0,60 s, garder 0,12 s au bord de chaque coupe. Ces durées sont exprimées en temps de timeline, y compris quand le clip vidéo est accéléré ou ralenti.
- L’Inspecteur affiche les plages détectées avec cases à cocher, leur durée et le total retenu. **Tout cocher** et **Tout décocher** agissent sur la liste; cliquer une plage place le curseur à son début pour l’écouter. Les plages actives sont surlignées sur la timeline. **Appliquer N coupes** crée une seule édition annulable; le ripple coupe aussi les éléments qui traversent ces intervalles et décale les éléments suivants.
- Une analyse ou la vérification de la source peut être annulée. Si la sélection ou le montage change pendant le traitement, l’opération s’arrête et ne peut pas appliquer de coupes. Le fichier est revérifié avant et après l’analyse, puis avant l’application.
- Si les plages cochées couvrent tout le clip, une confirmation supplémentaire est nécessaire. Un fichier vidéo sans piste audio reçoit un message explicite; l’analyse traite uniquement la première piste audio de la source, avant gain et sourdine.
- Une piste verrouillée qui serait touchée par le ripple, une séquence narrative dans une plage ou un traitement audio dont le minutage serait déplacé bloque l’application. Cela inclut l’enveloppe et le ducking appliqués au son intégré d’une vidéo. La vérification du projet, du clip, des bornes, de la vitesse, des réglages, de la révision et de l’empreinte est répétée avant la coupe; un import ou un enregistrement voix en cours bloque aussi le commit.
- La suppression de silence est distincte de la suppression de mots d’hésitation parlés (euh/ah), qui nécessite la transcription et une revue séparée.

## Maquettes déterministes de conception

- `mockup/timeline-video-speed.png` — vidéo sélectionnée et panneau Vitesse.
- `mockup/timeline-audio-pause-review.png` — panneau large avec les six plages visibles et l’action d’application.
- `mockup/timeline-compact-pause-review.png` — état compact : la liste défile et l’action reste après la dernière plage.
- `mockup/timeline-pause-analysis-cancelling.png` — analyse locale avec l’action **Annuler**.
- `mockup/timeline-full-clip-confirmation.png` — avertissement et confirmation avant le retrait total du clip.
- `render_mockups.py` réutilise la capture live et dessine les états de conception avant implémentation. Les résultats listés dans la maquette de revue sont des exemples synthétiques, pas l’analyse de `exp_mirinda.mp3`.

## Décisions de sécurité de montage

- La source reste intacte; seules les références de clips dans la composition changent.
- FFmpeg s’exécute localement sous l’ordonnanceur partagé et son arbre de processus peut être arrêté. Si aucun son exploitable ou aucune pause assez longue n’est détecté, aucune coupe n’est proposée. Si le média ou le montage change pendant l’analyse, le résultat est périmé et l’opération est annulée.
- Les coupes ripple modifient les clips vidéo, audio, images et texte qui traversent les intervalles, puis décalent les suivants. Toutes les plages sont une seule transaction annulable.
- Les séquences narratives sont bloquées avec une explication; leur chemin d’édition doit être traité séparément. Les suffixes produits par le ripple restent rattachés à leurs groupes de clips liés.
- Le bundle diagnostique final compile la réorganisation : `de263a15531461305a49a8551154fab1a1411ce1307eca953de1f8b4c7dc0079`, SHA-256 exécutable `268b2940a49d7da809b5771528db1fd646c91254f99cab419079de83d1a241cc`.

## Inventaire code / capture

Capture live de référence : aperçu central et timeline pleine largeur; panneau Inspecteur fermé; sélection audio et curseur en fin de composition. Code intégré : le menu **Panneaux** ouvre l’Inspecteur à droite. La revue des pauses apparaît en tête pour un clip audio; sur vidéo, l’Inspecteur expose d’abord les bornes et **Vitesse**, puis la revue des pauses.

### Revue d’une build antérieure

- La capture synthétique [Timeline, 1920 × 1080](post-build-de263a15/editing-studio-timeline.png) montre **Pauses du clip** en tête de l’Inspecteur et le clip vidéo sélectionné. La capture [Montage vidéo, 1920 × 1080](post-build-de263a15-montage-video/editing-studio-montage-video.png) confirme le même panneau au même emplacement dans cette vue.
- Dans cette capture antérieure, le champ **Vitesse** se trouvait sous le pli. La build finale a ensuite déplacé la revue des pauses après le panneau vitesse pour corriger sa découvrabilité.
- Les captures ont été examinées visuellement. Les manifestes gardent `actionParityTested: false` et `releasePackageTested: false`. La fixture a des sources synthétiques/absentes et un aperçu noir. Aucun bouton d’analyse ou d’application n’a été cliqué, aucune source Mirinda n’a été analysée, aucune coupe réelle n’a été faite.
- La compilation a sept avertissements : la réexportation publique inutilisée de `CompositionSilenceState` et `SilenceAnalysisReview`, ainsi que des éléments inutilisés préexistants dans les modules speech, composition, Flow et storage. Aucun avertissement n’est une erreur de compilation. `cargo fmt --check`, `git diff --check` ciblé et `node --check` du script de capture passent. Aucun test n’a été lancé. Le bundle n’a pas été activé et la fenêtre utilisateur n’a pas été redémarrée.

### Build finale et revue visuelle

- Le build diagnostique `gui-diagnostics`, compilé en mode développement hors du répertoire `target/debug` utilisé par la session ouverte, passe avec quatre avertissements d’éléments inutilisés. SHA-256 du binaire capturé : `6075668022f0ac7dccfa24a9de26950a30a025634efdd48fca88c5c402f8d163`.
- Quatre captures à 1920 × 1080 ont été inspectées : [Timeline — audio](post-build-readable-timeline-audio-2026-11-04/editing-studio-timeline.png), [Timeline — vidéo](post-build-readable-timeline-video-2026-11-04/editing-studio-timeline.png), [Montage vidéo — audio](post-build-readable-montage-video-audio-2026-11-04/editing-studio-montage-video.png) et [Montage vidéo — vidéo](post-build-readable-montage-video-video-2026-11-04/editing-studio-montage-video.png). La vitesse, sa valeur et ses préréglages sont visibles sans défilement sur les captures vidéo. La carte pauses et son aide agrandie tiennent dans les captures audio.
- Chaque manifeste confirme `fixtureRevisionUnchanged: true`, `visualInspectionComplete: true`, `actionParityTested: false` et `releasePackageTested: false`. Les captures montrent l’état avant analyse; les médias synthétiques ne sont pas chargés dans l’aperçu, qui reste noir. Aucun bouton d’analyse ou d’application n’a été cliqué, aucune source Mirinda n’a été analysée et aucune coupe réelle n’a été faite. La build diagnostique n’a pas remplacé ni redémarré la session de montage ouverte.

L’option existante **Fusionner les silences courts** appartient à l’outil séparé d’analyse de parole. Elle rapproche les segments de parole lorsque leur écart ne dépasse pas 0,35 s; elle ne supprime pas ce temps de la timeline. L’Inspecteur de parole de **Montage vidéo** classe les passages d’une vidéo, puis conserve le clip source quand il crée les pistes classées.

## Revue interne de conception

- La tâche est nommée dans le panneau; les plages et la durée retirée restent visibles avant application.
- Les commandes de vitesse sont regroupées dans l’Inspecteur et ne chargent pas la barre d’outils de Timeline.
- L’action de suppression décrit explicitement son impact sur les autres pistes; l’annulation existante reste la récupération.
- La maquette large est fondée sur la capture live. Les états compacts et les interactions clavier devront être vérifiés sur le build avant de déclarer l’interface prête.
