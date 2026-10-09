# Composition Canvas/WebCodecs — projet 00000008

Cette composition est dessinée de façon déterministe en TypeScript + Canvas 2D. Les images sont indexées par `frame / 30`; aucun cadre de la vidéo de référence n’est utilisé comme image de sortie. Aucune image fixe n’est générée, et la règle « 12 images par scène » de Google Flow ne s’applique pas à ce flux.

Le rendu H.264 utilise `VideoEncoder` WebCodecs dans Chrome Headless Shell, puis FFmpeg remuxe l’audio AAC de la source sans réencoder les images vidéo. Le rapport nomme séparément le moteur, les dimensions, le nombre d’images, l’audio réutilisé, le MP4 et les SHA-256. Le choix matériel de WebCodecs n’est pas exposé par ce build Chrome; il n’est donc pas revendiqué.

Lancement protégé depuis le dépôt :

```powershell
pnpm run agent:scripts -- approve-run video.canvas-webcodecs-render --project-id projet-7364f9b0-7114-43cd-87ce-2e768c5039eb --approval-text "Autorisation du rendu Canvas/WebCodecs pour le projet 00000008." --input projectId=projet-7364f9b0-7114-43cd-87ce-2e768c5039eb --input quality=preview
```

La qualité `preview` sort en 1280 × 720; `final` sort en 1920 × 1080. Les deux sorties gardent 30 i/s, 1 732 images et une durée de 57,733 s.