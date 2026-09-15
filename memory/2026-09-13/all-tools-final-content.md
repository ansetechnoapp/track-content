# Contenu final multi-outils — 2026-09-13

## Contexte

Création automatisée d’un contenu vertical original sur la reconnaissance d’un chat par une IA, sans dépense, depuis `C:\Users\kevin\Allproject\track_content`.

## Symptôme observé

Le rendu 1080×1920 direct était trop lent sur le CPU disponible. Motion Canvas affichait correctement sa scène après sélection de l’interface et a rendu un MP4 vertical; CapCut pouvait recevoir un brouillon local mais son moteur d’export exact du service n’était pas initialisé.

## Cause confirmée

Le rendu Remotion direct en pleine définition consommait trop de temps sur cette machine. Le service `tools/capcut-export-service.mjs` contient une garde `nativeExactEngineReady()` qui retourne `false`; il refuse donc tout export de remplacement.

## Résolution

Le contenu a été rendu par Remotion en 540×960, puis mis à l’échelle et encodé en 1080×1920 par FFmpeg. Manim, Motion Canvas et Blender ont fourni des éléments distincts; ImageMagick a produit les 120 images de cadence, les conversions et le recadrage de la carte OBS. Whisper.cpp a produit une transcription locale, FFsubsync a recalé les sous-titres, Subtitle Edit et Audacity ont été ouverts pour contrôle. Un brouillon CapCut local de 45,38 s a été créé et ouvert.

## Prévention

Conserver le rendu basse définition puis l’upscale contrôlé sur cette machine, vérifier systématiquement avec FFprobe, ne jamais présenter un export FFmpeg comme un export natif CapCut et garder les limites d’outils visibles dans le manifeste.

## Validation

Le fichier `work/all-tools-content-2026-09-13/final/comment-ia-reconnait-un-chat.mp4` est H.264/AAC, 1080×1920, 30 i/s, 45,376 s. Des images aux temps 0, 10, 30 et 40 s ont été inspectées. Le brouillon CapCut `Comment IA reconnait un chat` a été créé avec une piste vidéo et 45,38 s.

## Limites / risques

GIMP 3 présente une incompatibilité locale libpango en mode batch; OBS n’a pas chargé sa collection personnalisée en ligne de commande; la voix système française n’était pas installée, ce qui dégrade la transcription automatique. Les visuels et le script sont originaux; aucune vidéo d’un autre créateur n’a été réutilisée.
