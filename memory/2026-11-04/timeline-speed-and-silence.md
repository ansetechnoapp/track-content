# Studio de montage — vitesse vidéo et coupe des silences

## Contexte

Le 4 novembre 2026, l’utilisateur a autorisé l’ajout des options manquantes discutées après l’audit de la timeline : vitesse de lecture vidéo et retrait automatique des pauses. Le périmètre reste **Timeline / Montage vidéo**; **Texte & audio** sert au motion design des textes à l’écran.

## Symptôme observé

La capture fournie par l’utilisateur montrait **Texte & audio**, pas l’inspecteur Timeline. Une capture live antérieure de Mirinda montrait un Inspecteur fermé. Le modèle savait déjà régler la vitesse vidéo mais l’interface ne l’exposait pas. L’analyse de parole classait des segments; elle ne coupait pas les silences.

## Résolution

- L’Inspecteur vidéo expose une vitesse de 0,25× à 4×, des presets 0,5× / 1× / 1,5× / 2× et une durée recalculée. Les pistes verrouillées sont protégées; l’interface avertit que HyperFrames refuse encore l’export des vitesses variables.
- **Pauses du clip** est en tête de l’Inspecteur de **Timeline** et **Montage vidéo** pour un clip audio ou vidéo. FFmpeg local propose les silences selon le seuil, la durée minimale et la marge paramétrables; la revue permet de désélectionner des plages et surligne celles qui seront coupées.
- L’application de plusieurs plages est une transaction ripple unique et annulable. L’opération coupe/décale les éléments vidéo, image, audio et texte; elle refuse une séquence narrative ou une piste verrouillée touchée. Les suffixes générés restent attachés aux groupes liés.
- Source, projet, composition, clip, réglages, vitesse et révision sont revérifiés; les hash source sont contrôlés avant/après analyse et avant coupe. Une importation, un enregistrement vocal ou le passage en lecture seule bloque la validation finale.
- Le traitement cible les silences acoustiques. Il ne détecte pas les hésitations prononcées comme « euh »; ces mots demandent transcription et revue distinctes.

## Validation

- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check`, `git diff --check` ciblé et `node --check native/track-content-desktop/packaging/test-gui-snapshots.mjs` passent.
- `Build-AgentUpdate.mjs --diagnostics` réussit avec le bundle `de263a15531461305a49a8551154fab1a1411ce1307eca953de1f8b4c7dc0079`; SHA-256 exécutable `268b2940a49d7da809b5771528db1fd646c91254f99cab419079de83d1a241cc`. La compilation relève 7 avertissements (réexportations de types inutilisées et avertissements déjà présents ailleurs), sans erreur. Aucun test automatisé n’a été ajouté ou lancé.
- Les captures diagnostiques synthétiques [Timeline, clip vidéo](../../design/native-desktop-mockups/studio-timeline-speed-pauses-2026-11-04/post-build-de263a15/editing-studio-timeline.png) et [Montage vidéo, clip vidéo](../../design/native-desktop-mockups/studio-timeline-speed-pauses-2026-11-04/post-build-de263a15-montage-video/editing-studio-montage-video.png) ont été inspectées. Elles confirment la position visible du panneau Pauses du clip. Les captures montrent les contrôles au repos seulement; aucune analyse, application, export ou interaction clavier/souris n’a été faite.

## Limites et précautions

Les fixtures sont synthétiques, leurs médias vidéo sont absents et l’aperçu reste noir. Aucun média Mirinda n’a été analysé ou modifié. Le paquet Release n’a pas été testé. Le bundle diagnostique n’a pas été activé dans le raccourci Windows; la fenêtre utilisateur n’a pas été redémarrée ni manipulée. Les contrôles ne seront visibles dans cette fenêtre qu’après démarrage du nouveau bundle.

## Prévention

Pour les prochaines tâches, garder les contrôles de coupe et vitesse dans **Timeline / Montage vidéo**. Ne pas confondre silence acoustique, mot d’hésitation et texte animé; ne pas ramener **Texte & audio** à une surface de sous-titres/voix.
