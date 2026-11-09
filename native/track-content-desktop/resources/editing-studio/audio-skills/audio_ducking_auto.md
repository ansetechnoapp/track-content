# Skill Audio : Ducking automatique & Mixage Voix/Musique

## Intention artistique & fonctionnelle
Ce skill automatise l'atténuation du fond sonore (musique d'ambiance, nappes synthétiques, bruitages continus) chaque fois qu'une réplique ou une voix off est émise. Il résout le conflit fréquent entre immersion musicale et clarté de la voix, sans exiger une découpe manuelle de chaque volume de plan.

## Principes de calibrage acoustique
1. **Seuil d'atténuation (Gain reduction)** :
   - Voix explicative ou éducative : **-14 dB à -18 dB** (priorité absolue au message).
   - Bande-annonce ou fiction dramatique : **-9 dB à -12 dB** (la musique conserve sa tension).
2. **Temps d'attaque (Attack)** :
   - **40 ms à 70 ms** : Permet à la musique de s'effacer juste avant la première consonne percutante sans sensation de coupure artificielle.
3. **Temps de relâchement (Release)** :
   - **350 ms à 500 ms** : Réouverture progressive et musicale du volume lorsque la voix s'arrête, évitant l'effet de « pompage ».
4. **Maintien (Hold)** :
   - **150 ms à 250 ms** : Empêche la musique de remonter intempestivement entre deux phrases rapprochées.

## Directives d'application dans Track Content Desktop
- Identifier les pistes cibles : piste `Musique` (ducking esclave) et piste `Voix` (déclencheur sidechain).
- Appliquer les paramètres dans l'Inspecteur `Mixage & Dynamique` de l'atelier `Audio`.
- Vérifier au lecteur vidéo que les transitoires vocales ne sont jamais écrasées par les fréquences graves ou médiums de la musique.
