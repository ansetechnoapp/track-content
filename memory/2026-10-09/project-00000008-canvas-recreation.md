# Recréation Canvas/WebCodecs — projet 00000008

## Portée historique

Ce compte rendu décrit un état antérieur du projet, avant le retour utilisateur à 5/20 et la reprise de finition. Le fichier appelé « Livrable » ci-dessous est un ancien rendu, pas l’aperçu courant ni une validation. Pour l’état à la pause et les leçons transversales, consulter `project-00000008-lecons-production-video.md`.

Le 8 octobre 2026 à 15:18:44 (heure locale UTC+01:00, message utilisateur de la session Codex `01a11b45-b428-7273-9e70-8624fde49a81`), l’utilisateur a évalué à 5/20 la première version et l’a jugée loin de la vidéo source. Il a clarifié à 15:26:15 le même jour que « 12 images par scène » ne s’applique pas à ce type de production et relève surtout de Google Flow. Il faut distinguer la génération directe d’un bitmap du dessin algorithmique de chaque frame. Erreur de datation corrigée ici : cette note inscrivait le retour au 9 octobre parce qu’elle a été rédigée après minuit; l’horodatage du journal de session fait foi.

## Production

- Référence : `project/00000008/A calm product promo animation for Claude- a Fable 5.5 video.mp4`, 1280 × 720, H.264, 30 i/s, 57,733 s, audio AAC stéréo 48 kHz.
- Revue corrigée à une capture par seconde; storyboard et minutages consignés dans `project/00000008/production/source-review.md` et `plan.md`.
- Nouvelle composition TypeScript + Canvas 2D dessinée indépendamment par frame, encodée en H.264 par WebCodecs. FFmpeg remuxe l’AAC source. Aucun cadre de la référence n’est copié.
- Livrable : `project/00000008/production/canvas-webcodecs/renders/58e1f253-d616-4290-86f4-c3f4c1ed9dc1-final.mp4`, 1920 × 1080, 30 i/s, 1 732 frames, 57,733 s, H.264 High + AAC stéréo 48 kHz. SHA-256 `4e2454bc5d2fa1d2ebcf3677c1b5fbca5caddf509a471e9f7a6b02c6049252f9`. Rapport machine voisin sous Desktop `artifacts/canvas-webcodecs`.
- L’audio source a été remuxé sans réencodage; il n’a pas été écouté séparément. Chrome n’expose pas le choix effectif de l’encodeur matériel; aucune accélération n’est revendiquée.
- Un essai isolé de génération directe d’une image de mascotte a été exclu. Le MP4 final ne contient pas d’images générées, de séries fixes, ni de repères Google Flow à douze images par scène.
- Une comparaison des premiers instants avec la référence a entraîné l’agrandissement du texte « hello ». L’inspection des aperçus ne prouve pas une fidélité pixel à pixel; le nouvel avis de l’utilisateur est en attente.

## Export CapCut et causes d’échec rencontrées

- L’audit du registre a d’abord signalé l’absence du titre et du `projectId` dans `Info.md`. Les valeurs existaient mais n’étaient pas entourées de backticks, format exigé par le lecteur de l’audit. Le lecteur du manifeste exige aussi des backticks autour de l’identifiant de dossier local et les libellés `Identifiant Studio (`projectId`)` / `Identifiant CapCut (`draftId`)`. Les valeurs d’identité n’ont pas changé; le format canonique a été rétabli. L’audit passe ensuite : 8 dossiers, 8 projets Studio, 8 Desktop, 7 brouillons actifs référencés parmi 26 découverts, état synchronisé.
- Le registre des scripts agents avait une `executionDisabledReason` périmée disant que `capcut.production-export` ne vérifiait pas le `draftId`. L’inspection du code a confirmé les gardes existantes : lecture unique du projet canonique, comparaison du titre et des deux identifiants au manifeste, résolution unique du brouillon par `draftId`, titre CapCut exact, application fermée, schéma 360000, empreinte de timeline, snapshots/restauration et vérification de quatre miroirs. La désactivation périmée a été retirée; aucun garde-fou n’a été contourné.
- Le premier lancement approuvé du générateur de manifeste a échoué avant écriture parce que l’identifiant local dans `Info.md` n’était pas entre backticks. Ce format a été corrigé, puis le manifeste a réussi avec un seul MP4 16:9, 57,733 s.
- L’export protégé a ajouté ce clip sur `Track Content · Fable 5.5 · Recréation Canvas · 2026-10-09` au brouillon `297D66A0-CA21-447D-818A-5EA881DC02EB`. Le draft était vide : le canevas 16:9 a donc été réglé par le service. Les pistes/segments préexistants sont signalés inchangés; les 4 miroirs sont synchronisés; l’audio est présent. Le fichier interne et la copie du dossier sont intégrés au brouillon.
- Le MP4 local est le livrable prêt à lire. L’export MP4 natif depuis l’éditeur CapCut reste à effectuer dans l’éditeur; le CLI d’insertion n’effectue pas ce rendu natif.

## Entretien des outils et prévention

- `tools/agent-script-registry.mjs` reflète désormais les contrôles réellement présents dans `tools/capcut-production-export.mjs`.
- `tools/create-capcut-manifest.mjs` indique désormais le moteur réel Canvas 2D + WebCodecs et `project/AGENTS.md` décrit le rendu local comme Canvas/WebCodecs plutôt que comme HyperFrames.
- Avant toute future génération de manifeste, conserver le schéma `Info.md` exact utilisé à la fois par l’audit et les outils; éviter les identifiants en texte libre sans backticks.
- Après une migration de sécurité, comparer la raison de désactivation du registre au code effectif et réactiver seulement si toutes les validations décrites sont présentes. Ici, le garde-fou draftId était déjà dans le service et la bonne correction était d’aligner le registre, pas de supprimer le contrôle.
