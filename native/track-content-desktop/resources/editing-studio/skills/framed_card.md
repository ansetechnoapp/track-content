# Skill Motion Design : Carte encadrée

## Intention artistique
La carte encadrée structure visuellement le message. Elle détache une citation ou une information essentielle du fond vidéo complexe grâce à un conteneur graphique harmonieux (fond translucide sombre et bordure animée).

## Chorégraphie du mouvement
1. **Entrée (0.3s) :** Expansion douce du cadre depuis le centre ou tracé des contours avec apparition simultanée du texte en opacité.
2. **Maintien (2.0s - 4.0s) :** Stabilité complète, haute lisibilité, mise en avant du texte centré ou aligné à gauche.
3. **Sortie (0.25s) :** Rétraction discrète du cadre et fondu de sortie coordonné.

## Règles de mise en œuvre pour l'agent
- **Substitution au sous-titre brut :** Retirer (`remove_text_clip`) ou transformer (`update_text_clip`) le clip texte brut d'origine lié au passage (`y = 85 %`) afin que la carte encadrée porte seule le texte du passage sans doublon en bas d'écran.
- Utiliser un fond avec transparence calibrée (ex: 85% d'opacité sombre) pour ne pas masquer violemment la vidéo.
- Conserver des marges généreuses (padding) à l'intérieur du cadre.
- Pour les propositions en partitions A/B :
  - **Partition A :** Cartouche épuré avec contour fin cyan.
  - **Partition B :** Cartouche avec badge supérieur et lueur ambrée.
