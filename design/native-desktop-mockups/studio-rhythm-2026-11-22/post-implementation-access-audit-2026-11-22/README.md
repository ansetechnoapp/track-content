# Audit des accès à Rythme — 22 novembre 2026

## Résultat de l’audit

Les contrôles d’habillage B-roll, d’assemblage A/B et de sélection de passages sont conditionnés à **Vues du Studio → Rythme**. Le bouton B-roll a quitté **Médias**. Les raccourcis contextuels qui ouvrent l’atelier B-roll et l’assemblage A/B sont eux aussi limités à **Rythme**; la commande **Trouver du B-roll pour ce passage (prompt agent)** reste une copie de prompt et n’ouvre pas l’atelier.

L’audit a trouvé une intégration incomplète : `EditingStudioView::Rhythm` existait, mais n’était pas inscrite dans `STUDIO_VIEWS`; la navigation et le dispatch de l’espace de travail ne pouvaient donc pas l’ouvrir. `generator_panel` n’avait aucun appelant. La vue est maintenant inscrite dans la navigation et routée vers le lecteur partagé et l’éditeur Composition. Le panneau générateur est appelé en disposition large et compacte, et les modes A/B, B-roll et sélection de passages se ferment quand on quitte **Rythme**.

La première capture de **Rythme** a révélé un second défaut : le même panneau B-roll d’inspection était dessiné dans l’atelier gauche et dans l’Inspecteur droit, ce qui affichait deux sélecteurs **Piste cible** avec l’avertissement egui `Second use of widget ID F109`. L’appel redondant a été retiré de `rhythm_panel_ui`; les réglages restent dans l’Inspecteur droit et dans son onglet compact.

## Captures diagnostiques

Ces images proviennent de fixtures synthétiques, d’un profil temporaire isolé et du binaire diagnostique `1e6b371cee0330a8ba49e85cec4ce2b493ce72996d69a106fac9a0d2c9f69aa1` (SHA-256 `b1524501e46ce232d26762462f0b230506b0c1ba3ac12e4e2da25feea3eb52ad`). Les manifestes indiquent `fixtureRevisionUnchanged: true`; aucun projet utilisateur n’a été ouvert.

- [Montage vidéo — Médias, sans bouton B-roll ni outils A/B / sélection](wide-montage/editing-studio-montage-video.png) — 1920 × 1028. Cette capture montre le retrait des commandes dans **Médias** et la barre timeline hors de **Rythme**.
- [Rythme — panneau B-roll et commandes de timeline, avant correction du doublon Inspecteur](wide-rhythm-before-fix/editing-studio-montage-video.png) — 1920 × 1028. Cette capture établit que les commandes sont bien dans **Rythme** et documente le défaut visuel qui a été corrigé dans le code après la capture.

## Validation et limite actuelle

Le premier build `gui-diagnostics` a réussi avec 195 avertissements `dead_code` dans l’arbre partagé et a produit les captures ci-dessus. Après la correction du panneau en double, le build suivant a échoué sur quatre erreurs dans le travail adjacent de séparation des modules : `MotionTemplateImportedAsset` absent dans `src/app.rs`, `complete_motion_template_dialog` et `complete_motion_template_io` absentes de `TrackContentApp` dans `src/app/capcut_support.rs`. Ces fichiers ont changé pendant la compilation; aucun diagnostic ne visait les modules de Rythme/B-roll. Ces erreurs empêchent actuellement la capture post-correction.

`git diff --check` passe. Un test unitaire vérifiant l’inscription de **Rythme** et le changement de panneau compact a été ajouté, mais n’a pas pu être exécuté dans le build bloqué. La capture finale du panneau B-roll après suppression du doublon reste donc à produire. `agent-control status` ne permet pas non plus une capture live : le schéma local est en version 16 alors que la fenêtre ouverte prend en charge la version 15.
