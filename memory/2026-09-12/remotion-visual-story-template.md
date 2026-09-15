# Templates Remotion réutilisables dans `/tools`

## Contexte

Le premier template réutilisable a été transformé en gestionnaire de templates dans la surface `/tools` (12 septembre 2026). Le projet doit rester sans abonnement, utiliser uniquement `pnpm`/`bun`, préserver `/studio` sans nouvelle fonctionnalité et livrer des fichiers récupérables dans le centre de résultats.

## Symptôme observé

La bibliothèque Motion existante proposait des animations Canvas et un preset maison, mais aucun modèle Remotion structuré pour produire rapidement plusieurs types de vidéos à partir d’images fournies manuellement.

## Cause confirmée

Il n’existait ni catalogue réutilisable, ni composition Remotion générique, ni stockage média local séparé, ni route de rendu liée à cette surface. Les résultats JSON pouvaient déjà être persistés dans le registre des outils, mais aucun MP4 Remotion configurable par durée n’était relié à cette surface.

## Résolution

- Ajout de `app/domain/motion-template-catalog.ts` : catalogue de 109 structures verticales (le template de départ + 108 variantes issues de 12 familles et 9 layouts), rôles d’images, normalisation, manifeste et pré-contrôle.
- La durée est libre entre 5 et 180 secondes, avec une cadence déterministe de 2 images par seconde : 5 s = 10 images, 60 s = 120 images. Le redimensionnement conserve les médias déjà affectés.
- Le changement de template conserve les médias déjà affectés, recalcule les rôles des slots et ne réinitialise le titre que lorsqu’il suivait encore le nom du template précédent.
- Ajout de `remotion/TemplateVideoComposition.tsx` et remplacement de la composition historique par `TemplateVideo` : layouts plein écran, détails, mosaïque, split, bande film, carte annotée, chronologie, preuve chiffrée et révélation CTA, avec placeholders et sous-titres optionnels.
- Ajout de `app/components/motion-template-workspace.tsx` : onglets « Templates vidéo », « Éditeur du template » et « Motion avancé », recherche/filtres, import manuel multiple ou glisser-déposer, aperçu `@remotion/player`, manifeste et rendu MP4 local.
- Suppression du générateur et des panneaux de prompts du flux Motion. Les anciens artefacts Motion sont nettoyés automatiquement par `/api/tools/artifacts/purge-motion-prompts`.
- Correction de l’hydratation Redux du template : la persistance n’est plus relancée en boucle lorsque le snapshot projet est mis à jour.
- Ajout de `app/api/motion/render/route.ts` et extension de `tools/remotion-render-service.mjs` : rendu local Remotion, prévisualisation 540×960 ou final 1080×1920, verrou mono-rendu, stockage sous `work/motion-renders`, contrôle FFmpeg de résolution/décodage/durée et téléchargement local avec CORS restreint.
- Le service `/api/motion/media` stocke les octets d’images dans `work/motion-media` avec métadonnées projet ; Redux/localStorage ne conservent que les identifiants, dimensions, noms et statuts, jamais `File`, `Blob` ou data URL.
- Les URLs de prévisualisation média sont toujours reconstruites avec le `projectId` courant ; les téléchargements image/MP4 utilisent `download=1` et un en-tête `Content-Disposition` explicite, séparé de l’aperçu inline.
- `MotionProjectSnapshot` passe en version 2 avec `templateVideo`, `selectedTemplateId` et l’onglet actif, tout en normalisant les snapshots historiques.
- Installation exacte et sans gestionnaire npm des paquets Remotion 4.0.524 (`remotion`, bundler, renderer, player, transitions, effects, shapes, zod-types, CLI) et `zod` 4.4.3.

## Prévention

- Toute nouvelle variation doit réutiliser le manifeste versionné, rester verticale 9:16 et conserver la cadence de 2 images par seconde.
- Les images restent manuelles et visibles dans `/tools`, avec action de remplacement et téléchargement ; les placeholders et le pré-contrôle signalent explicitement les images manquantes.
- Le rendu reste local, sans carte bancaire ni service cloud. Un seul rendu Remotion est accepté à la fois sur cette machine CPU.
- Les MP4 doivent passer le contrôle de dimensions, décodage FFmpeg et la relecture humaine dans CapCut avant publication.
- Les emplacements du storyboard doivent rester des boutons accessibles au clavier avec des relations ARIA explicites entre onglets et panneaux ; les URLs média doivent toujours transporter le `projectId`.
- Toute action de sélection d’un autre template doit passer par `switchTemplateDraft` afin de préserver les images importées et d’éviter une réimportation inutile.
- Le compteur d’import distingue désormais un remplacement d’image d’un nouvel emplacement rempli, afin de ne jamais afficher un total supérieur au nombre attendu.
- Les longues listes restent dans un conteneur défilant borné ; les optimisations qui masquent les cartes interactives de l’arbre d’accessibilité sont interdites.
- Les contrôles de fichier doivent rester focusables au clavier : préférer un masquage visuel accessible à `display: none`.

## Validation

- `pnpm run typecheck` : réussi.
- Build Vinext complet : réussi, route `/api/motion/render` détectée.
- Tests ciblés : `node --experimental-strip-types --test tests/motion-visual-story.test.ts tests/motion-visual-story-contract.test.mjs` : 6/6 réussis. La suite globale contient 258 tests : 256 réussissent ; 2 tests CapCut d’intégration sont bloqués parce que CapCut est ouvert, cause externe au template.
- `pnpm run typecheck` et `pnpm run build` : réussis.
- Tests ciblés du catalogue, du snapshot Redux et du contrat Motion : 11/11 réussis, y compris la conservation des médias lors d’un changement de template. La suite globale contient 258 tests : 256 réussissent ; 2 tests CapCut d’intégration sont bloqués parce que CapCut est ouvert, cause externe au template. Le contrat CORS local repasse également après retrait de l’exposition inutile des en-têtes internes.
- Démonstration navigateur validée sur `/tools?tool=motion` : 109 templates visibles, onglets distincts, durée 60 s affichant 120 images, thème clair cohérent et aucun générateur de prompt visible.
- Rendu local Remotion de démonstration validé en 540×960, 30 fps et 5,00 s ; réponse contrôlée par FFmpeg et URL de téléchargement locale retournée.
- Audit senior complémentaire : erreurs ESLint corrigées dans le workspace et `Root.tsx` (0 erreur sur les fichiers Motion/Remotion et le service local), sélection clavier d’un slot vérifiée dans le navigateur, import JSON média invalide renvoie maintenant `400` sans exception non gérée, accès média sans projet renvoie `400`, accès avec un autre projet `404`, accès avec le bon projet `200 image/png`.
- Audit approfondi complémentaire : état d’URL média temporaire supprimé pour éviter les fuites entre projets, téléchargement forcé vérifié (`inline` pour aperçu, `attachment` pour export), sélecteurs de fichiers rendus focusables et effet `content-visibility` retiré après constat d’une disparition des slots dans l’accessibilité ; contrôle ciblé Motion/Redux/runtime : 13/13.
- Smoke final après ces corrections : rendu Remotion réel de 5,00 s accepté en `200`, fichier MP4 de 70 313 octets en 540×960, `previewUrl` inline et `downloadUrl?download=1` distinct ; aucune régression ESLint détectée sur les fichiers concernés.
- Audit des limites média : la limite client et serveur est maintenant alignée à 10 Mo binaires ; la marge base64 et la taille JSON (16 Mo) sont séparées pour éviter le rejet involontaire des images proches de la limite. Nouveau smoke après redémarrage du service : health `200`, rendu Remotion 5,00 s `200`, 540×960, URL d’aperçu et URL de téléchargement distinctes.
- Validation finale après l’audit : `pnpm run build` Vinext réussit et la route `/api/motion/render` est bien détectée ; le contrôle ciblé reste à 13/13 et ESLint ciblé à 0 erreur.
- Suite globale relancée avec `pnpm test` : 258 tests exécutés, 256 réussis ; les 2 échecs restants sont exclusivement les intégrations CapCut qui refusent de créer un brouillon tant que l’application CapCut est ouverte.
- Audit du nom de fichier MP4 : un sidecar local de rendu conserve désormais le nom éditorial sûr ; le smoke final confirme `inline` pour l’aperçu et `attachment; filename*=...Audit-nom-fichier-5s-preview.mp4` pour le téléchargement.
- Correction de précision UI : le pré-contrôle indique maintenant correctement les `frames vidéo` (30 fps), séparément du nombre d’images manuelles (2 images/s).
- Correction qualité de rendu : chaque image importée reçoit désormais un mouvement Ken Burns léger et déterministe (zoom + translation alternée), avec débordement masqué pour préserver le cadre 9:16 et éviter l’effet diaporama.
- Smoke après activation du mouvement : MP4 Remotion 5,00 s accepté en `200`, 540×960, 178 317 octets ; aperçu `inline` et téléchargement nommé `Audit-mouvement-5s-preview.mp4` validés.
- Correction du pré-contrôle des snapshots anciens : un emplacement avec `mediaId` mais sans largeur/hauteur est maintenant signalé comme qualité non vérifiée au lieu d’être présenté comme contrôlé.
- Le badge de pré-contrôle passe également à « Prêt · vérifier » dès qu’un avertissement qualité subsiste, afin de ne pas confondre montage complet et montage entièrement validé.
- Isolation des rendus renforcée : les nouveaux MP4 portent le hash du projet dans leur sidecar et exigent le `projectId` courant ; aperçu et téléchargement corrects renvoient `200`, un autre projet renvoie `404`.

## Limites / risques

- Les images sont stockées dans `work/motion-media` (10 Mo maximum par image) ; un gros lot doit être compressé ou importé par étapes.
- Le premier rendu peut télécharger une fois Chrome Headless Shell (~113 Mo) dans le cache local Remotion ; aucun achat ni abonnement n’est requis.
- Les placeholders permettent de vérifier le montage, mais ne remplacent pas les images originales nécessaires à une livraison finale.
- La licence Remotion doit être relue avant de transformer ce template en produit automatisé public ; le projet actuel reste local et sans service payant.
