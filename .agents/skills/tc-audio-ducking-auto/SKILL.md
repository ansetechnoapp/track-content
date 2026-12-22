---
name: tc-audio-ducking-auto
description: "Atténue automatiquement la musique et l'ambiance lors des prises de parole pour garantir une intelligibilité optimale de la voix off. Utiliser quand : Narration superposée à une musique d'ambiance, transitions entre voix et interludes musicaux, mixage multipiste dynamique."
metadata:
source: track-content-desktop
section: audio
skill_id: audio_ducking_auto
entry_command: "editing-studio timeline"
---

# Ducking automatique & Mixage Voix/Musique

## Intention

Atténuer la musique sous les passages parlés selon l'intelligibilité recherchée, les réglages disponibles et le niveau réellement mesuré.

## Quand l'utiliser

Narration superposée à une musique d'ambiance, transitions entre voix et interludes musicaux, mixage multipiste dynamique.

## Quand ne pas l'utiliser

Ne pas utiliser pour normaliser le volume global en LUFS (utiliser audio_normalization_lufs).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show audio audio_ducking_auto
```

## Consigne agent

Applique le skill 'Ducking automatique & Mixage Voix/Musique' : identifie les pistes de voix et de musique, mesure les passages parlés et règle le ducking avec les contrôles réellement disponibles dans le Studio. Ajuste selon l'écoute et l'intelligibilité; ne force pas de valeurs fixes et préserve le traitement existant.

## Procédure détaillée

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
