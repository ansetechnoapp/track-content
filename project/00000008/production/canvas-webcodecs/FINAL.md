# Compte rendu de l’ancienne sortie — provisoire, rejetée

- **Statut :** l’utilisateur a évalué cette version à 5/20 et demandé une reprise. Ce document ne décrit pas un rendu final accepté.
- **Fichier :** `../renders/58e1f253-d616-4290-86f4-c3f4c1ed9dc1-final.mp4`.
- **Caractéristiques :** 1920 × 1080, 30 i/s, 1 732 frames, 57,733 s; H.264 High, AAC stéréo 48 kHz.
- **Audio :** l’ancienne commande FFmpeg utilisait `-c:a aac -b:a 192k`; elle réencodait l’audio. La mention antérieure « sans réencodage » était erronée. L’écoute séparée n’a pas été faite.
- **SHA-256 de cette version :** `4e2454bc5d2fa1d2ebcf3677c1b5fbca5caddf509a471e9f7a6b02c6049252f9`.
- **CapCut :** le fichier reste sur la piste `Track Content · Fable 5.5 · Recréation Canvas · 2026-10-09` du brouillon lié. Ce n’est pas un export natif de l’éditeur.
- **Images :** aucune image fixe générée ni aucun cadre de la référence n’était inclus; la méthode Canvas dessinait les frames par code. La convention « 12 images par scène » de Google Flow ne s’appliquait pas.
- **Contrôle correctif :** les transitions source ont été rééchantillonnées à 10 i/s et les écarts consignés dans `../source-review.md`. Les trois passes obligatoires sur la nouvelle sortie restent à faire.
