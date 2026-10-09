---
flow: canvas-webcodecs
storyboard: yes
format: 16:9
resolution: 1920x1080
fps: 30
duration_seconds: 57.733333
language: en
narration: none
---

# Brief — recréation visuelle de la vidéo Claude/Fable

## But

Recréer honnêtement le clip fourni avec une forte proximité de contenu, de cadrage, de palette, de rythme et de typographie. La première passe s’écartait fortement de la source et a reçu 5/20. Le premier essai de correction s’appuyait aussi sur une revue erronée de plusieurs repères; la comparaison image par image a révélé ce défaut et la séquence a été reconstruite depuis la source réelle.

## Direction

Fond ivoire, accent orange, symboles radiaux, graphiques, interfaces de travail, fenêtre Claude Code, mascotte pieuvre cubique, deux slogans puis wordmark. Le tableau complet des repères est dans production/source-review.md.

## Production

- Composition déterministe TypeScript + Canvas 2D; encodage H.264 par WebCodecs dans Chrome Headless Shell; muxage AAC et contrôle FFmpeg/FFprobe.
- Les images sont dessinées par frame en vecteurs et textes. Aucun cadre vidéo source n’est utilisé comme image de la sortie.
- Pas de génération directe d’une image ni de lot de douze images. La consigne « 12 images par scène » est destinée principalement à Google Flow et ne s’applique pas à cette composition.
- Le son source est réutilisé et remuxé; le rapport précisera les codecs et les dimensions effectivement obtenus.
- Cette recréation est une version de comparaison, pas une vidéo officielle de Claude.