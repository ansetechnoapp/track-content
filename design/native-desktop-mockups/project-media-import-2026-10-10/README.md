# Sélection, import vérifié et galerie du projet — 10 octobre 2026

## Périmètre et données de référence

Cette maquette ciblée précède la modification des contrôles UI. Elle couvre le navigateur Flow, le résultat d’un import et la galerie permanente **Médias du projet**. Le shell natif, les onglets et l’emplacement compact déjà livrés des actions média près de **Aller** sont conservés.

Les deux images affichées sont les fichiers WEBP effectivement présents dans le projet **La discipline bat la motivation** (`projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952`). La lecture des sources a confirmé 1376 × 768, 298 856 et 300 850 octets. Le résultat d’import proposé n’est pas une preuve d’exécution UI : il spécifie le rapport persistant qui doit être rendu après relecture et vérification.

## États et libellés à implémenter

- Ligne d’adresse : URL, **Aller**, **Sélectionner les médias**, puis **Importer (N)**. Sous 520 points disponibles, les deux commandes média se replient ensemble sous l’adresse.
- Le libellé **Sélectionner les médias** reste stable. Un état séparé indique préparation, sélection active ou pause et le nombre réellement retenu.
- Import est utilisable pendant la sélection. Il devient inactif sans médias ou pendant l’import et sa vérification. L’interface garde la page Flow ouverte.
- Après succès seulement, afficher le projet, le nombre de fichiers vérifiés, la galerie filtrée, le dossier et les détails.
- Dans la galerie, chaque élément indique son état disque et sa vérification. La provenance de ces deux fichiers est **Flow · source affichée**; le terme **Original** est réservé à une source originale confirmée.
- Navigation permanente : **Projets → projet → Médias du projet**. Les commandes Aperçu, Ouvrir, Dossier et Copier le chemin agissent sur le fichier vérifié.

## Maquettes

![Navigateur, sélection active et résultat persistant](navigator-selected-import-result.png)

![Galerie du projet avec les deux WEBP enregistrés](project-media-gallery.png)

## Comparaison code / captures avant modification

Le dock compact de la capture utilisateur du 10 octobre et les captures natives `sites-browser-controls-2026-10-10/live-dock-initial.png` et `live-dock-after-resize.png` confirment que **Sélectionner les médias** et **Importer (N)** sont déjà placés près de **Aller** dans le dock compact. Ils ne couvrent pas le panneau complet, le contrôle de sélection, le reçu, ni une galerie. Le code `src/sites/flow_browser/ui.rs` montre encore le bouton **Connexion Google**, le libellé conditionnel **Terminer la sélection**, et une consigne demandant une activation séparée. Le mode initial et le panneau complet n’ont donc pas le même parcours que le dock compact.

Les propriétaires existants déterminent les limites de l’implémentation : contrôles et session dans `src/sites/flow_browser`, écriture atomique déjà existante dans `src/sites/flow_browser/media_import.rs`, lectures SQL dans `src/storage.rs`, composants d’aperçu et d’ouverture dans `src/app/artifact_preview_ui.rs`, données de classification dans `src/app/media_ui.rs`. Le dossier et le reçu existants ne sont pas déplacés.

## État de la preuve

Ces deux PNG restent des maquettes de décision. Après l’implémentation, la capture réelle du binaire natif [montre les deux médias dans la galerie](../../../work/gui-diagnostics/project-media-proof-20261010/project-media-gallery-final-12.png) avec le projectId et les vérifications. Elle utilise une copie temporaire de la base SQLite et des copies des fichiers Flow dont les SHA-256 correspondent aux deux sources présentes dans le projet; l’en-tête replié est lisible sans commandes tronquées.

Le navigateur CEF réel du shell a été lancé sur une page loopback et un profil de test isolé. Les captures [initiale](../../../work/gui-diagnostics/flow-controls-final-20261010/initial.png) et [après 240 mouvements](../../../work/gui-diagnostics/flow-controls-final-20261010/stress.png), avec le [rapport](../../../work/gui-diagnostics/flow-controls-final-20261010/report.json), montrent les commandes près d’**Aller**, le viewport Chromium rendu et `misplaced_frames: 0`. La suite native passe à 293 réussis, 0 échoué et 1 ignoré. Une relance récente du diagnostic s’est arrêtée au contrôle de pixel GDI blanc alors que Chromium avait chargé sa page; son rapport d’échec est conservé séparément.

La page loopback n’est pas une session Google Flow connectée et aucun nouvel import de service n’a été déclenché pendant cette recette. Les deux fichiers affichés dans la galerie sont les médias déjà enregistrés, répliqués sans altération dans le profil isolé. L’ouverture réelle des actions fichier dans l’interface, une session Flow authentifiée et la réouverture après redémarrage restent des limites de validation explicites; ne pas présenter une maquette ou la page loopback comme une observation de Flow.
