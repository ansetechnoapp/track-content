# Skill Motion Design : Titre cinématique

## Intention artistique
Le titre cinématique impose une présence forte. Inspiré des génériques de films et documentaires modernes, il utilise un lettrage généreux, un espacement maîtrisé (tracking) et un mouvement lent et majestueux.

## Chorégraphie du mouvement
1. **Révélation (0.5s - 0.7s) :** Apparition progressive par démasquage ou expansion d'espacement des lettres (tracking reveal).
2. **Phase de maintien (2.0s - 3.5s) :** Dérive imperceptible (subtle drift de 2 à 3 pixels) pour garder la vie sans distraire de la lecture.
3. **Transition de sortie (0.4s) :** Fondu enchaîné vers le sujet ou glissement latéral coordonné avec la première coupe de plan.

## Règles de mise en œuvre pour l'agent
- **Substitution au sous-titre brut :** Retirer (`remove_text_clip`) ou transformer (`update_text_clip`) le clip texte brut d'origine lié au passage (`y = 85 %`) afin que le titre cinématique remplace le sous-titre brut sans doublon ni collision visuelle.
- Privilégier une graisse lourde (Bold / Extra Bold / Black).
- Veiller à ce que le titre ne masque pas les visages ou actions clés du plan sous-jacent.
- Dans les partitions A/B :
  - **Partition A :** Titre centré imposant avec lettrage blanc crème et ombre douce.
  - **Partition B :** Titre décentré en bas à gauche avec filet d'accent coloré.
