# Skill Montage Vidéo : Zoom punch-in cinématique

## Intention artistique
Le punch-in (zoom numérique sélectif) crée instantanément de la proximité et de l'intimité avec l'intervenant ou le sujet. Il brise la monotonie du plan d'ensemble en créant un rythme visuel similaire à un tournage multi-caméras.

## Méthode de cadrage et de trajectoire
1. **Facteur d'échelle mesuré (115% à 125%) :** Ne jamais dépasser 130% sur des sources 1080p pour éviter toute dégradation visible de la netteté ou bruit excessif.
2. **Recentrage anatomique :** Réaligner l'axe de recadrage sur les yeux du sujet (règle des tiers supérieure) ou sur le centre d'intérêt actif, sans couper le menton ni décentrer bizarrement la tête.
3. **Deux modes de déclenchement :**
   - **Cut instantané (1 frame) :** Le zoom se produit exactement sur la consonne d'attaque du mot clé. Idéal pour les punchlines franches.
   - **Push fluide (6 à 12 frames) :** Mouvement court avec accélération et décélération en courbe de Bézier (ease-in-out). Idéal pour une transition dramatique ou un propos sérieux.

## Règles de mise en œuvre pour l'agent
- **Conservation de la résolution :** Vérifier que la source dispose d'assez de pixels utiles pour supporter l'échelle demandée.
- **Alternatives A/B :**
  - **Partition A (Punch-in cut franc) :** Découpe du clip en sous-segment à 118% d'échelle, synchronisé sur le mot d'emphase.
  - **Partition B (Push-in progressif / Travelling avant virtuel) :** Animation continue d'échelle de 100% à 115% sur toute la durée de la phrase.
- **Rétablissement :** Revenir impérativement au plan normal (100%) dès le changement de phrase ou sur la coupe suivante.
