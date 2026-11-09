# Skill Motion Design : Liste séquencée

## Intention artistique
La liste séquencée guide le regard du spectateur en accompagnant le déroulé oral point par point. Chaque élément apparaît au moment précis où il est mentionné, créant une progression visuelle stimulante.

## Chorégraphie du mouvement
1. **Entrée échelonnée (Stagger) :** Chaque ligne glisse vers la droite ou le haut avec un décalage de timing (0.4s à 0.8s d'écart selon le rythme verbal).
2. **Puce d'emphase :** Une pastille colorée ou un numéro s'anime à l'arrivée de chaque item.
3. **Maintien d'ensemble :** Les éléments précédents restent affichés avec une opacité légère ou complète pour garder la vue globale de la liste.
4. **Sortie collective :** Disparition douce à la fin du passage.

## Règles de mise en œuvre pour l'agent
- **Substitution au sous-titre brut :** Retirer (`remove_text_clip`) le clip texte brut d'origine lié au passage (`y = 85 %`) pour que les lignes séquencées remplacent le sous-titre brut sans doublon ni collision en bas d'écran.
- Créer des clips distincts pour chaque ligne afin qu'ils restent déplaçables et ajustables.
- Aligner proprement la colonne de gauche et respecter l'interligne.
- Proposer si besoin une Partition A (apparition verticale en cascade) et une Partition B (apparition horizontale avec badges).
