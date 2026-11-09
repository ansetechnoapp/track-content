# Skill Motion Design : Mot cinétique 2D

## Intention artistique
Le mot cinétique 2D permet d'ancrer une idée percutante à l'écran. Il ne s'agit pas d'un simple sous-titre, mais d'un geste typographique qui traduit visuellement l'inflexion vocale et l'énergie du message.

## Chorégraphie du mouvement
1. **Entrée (0.2s - 0.3s) :** Glissement dynamique (slide-up ou slide-in) couplé à un fondu rapide.
2. **Accentuation (au beat / mot cible) :** Si un mot clé est ciblé, il subit une légère pulsation d'échelle (1.1x) avec changement de teinte vers la couleur d'accent.
3. **Maintien lisible (1.5s - 2.5s) :** Stabilisation parfaite pour laisser au spectateur le temps d'assimiler le message sans distraction.
4. **Sortie douce (0.2s) :** Fondu descendant ou dissipation fluide avant la transition du plan.

## Règles de mise en œuvre pour l'agent
- **Substitution au sous-titre brut :** Retirer (`remove_text_clip`) ou transformer (`update_text_clip`) le clip texte brut existant lié au passage (`y = 85 %`) pour que le mot cinétique remplace le sous-titre brut sans doublon ni superposition à l'écran.
- Placer le texte avec le rôle `graphic` (`Texte graphique`).
- Utiliser un contraste élevé avec le fond vidéo (ombres portées douces ou lettrage épais).
- Ne pas déformer la typographie. Conserver une hiérarchie nette.
- Si demandé dans les partitions temporelles, générer la partition A (mise en valeur directe) et la partition B (mise en valeur avec zoom d'emphase).
