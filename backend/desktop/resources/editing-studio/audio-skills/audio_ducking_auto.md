# Skill Audio : Ducking automatique & Mixage Voix/Musique

## Intention artistique & fonctionnelle
Ce skill automatise l'atténuation du fond sonore (musique d'ambiance, nappes synthétiques, bruitages continus) chaque fois qu'une réplique ou une voix off est émise. Il résout le conflit fréquent entre immersion musicale et clarté de la voix, sans exiger une découpe manuelle de chaque volume de plan.

## Principes de calibrage acoustique
1. Identifier les pistes et les réglages réellement disponibles dans l'Inspecteur audio.
2. Calibrer l'atténuation et les temps d'attaque/relâchement en écoutant la voix avec la musique; préserver le traitement existant.
3. Ne pas appliquer de valeurs fixes à tous les projets; le niveau dépend du contenu, du mix et de la cible de livraison.

## Directives d'application dans Track Content Desktop
- Identifier les pistes cibles : piste `Musique` (ducking esclave) et piste `Voix` (déclencheur sidechain).
- Appliquer les paramètres dans l'Inspecteur `Mixage & Dynamique` de l'atelier `Audio`.
- Vérifier au lecteur que les consonnes restent intelligibles et que la musique remonte naturellement entre les phrases.
