# Skill Montage Vidéo : Speed Ramp & Arrêt sur image (Freeze)

## Intention artistique
Le remappage temporel (speed ramp) et l'arrêt sur image (freeze frame) sculptent le temps perçu. Ils permettent d'accélérer les phases de transition banales pour s'attarder avec intensité sur l'instant décisif, apportant une dynamique cinématographique forte.

## Méthode de remappage et de calage
1. **Courbe de vitesse (S-Curve) :** Éviter les sauts de vitesse brusques sans transition. Utiliser une rampe progressive d'accélération (ex: 100% -> 250% sur 10 frames), puis une décélération nette vers la vitesse cible ou l'arrêt.
2. **Durée du freeze :** Un arrêt figé doit durer entre 0.6 et 1.2 seconde. Au-delà, le spectateur perçoit un bogue de lecture.
3. **Traitement de l'arrêt figé :** Pendant l'arrêt, appliquer éventuellement un micro-zoom lent continu (1% à 2%) ou un léger effet de mise en valeur pour maintenir le vivant.
4. **Synchronisation sonore :** Associer la rampe à un effet sonore de montée en fréquence (riser ou whoosh) et l'arrêt à un impact feutré ou un silence total.

## Règles de mise en œuvre pour l'agent
- **Maintien de la cadence :** Respecter les 60 i/s du projet lors du ré-échantillonnage temporel.
- **Alternatives A/B :**
  - **Partition A (Ralenti progressif puis reprise vive) :** Rampe fluide 100% -> 40% sur le geste clé, puis reprise à 100%.
  - **Partition B (Freeze frame d'impact avec isolation) :** Arrêt net sur une frame exacte pendant 0.8s avec reprise instantanée.
