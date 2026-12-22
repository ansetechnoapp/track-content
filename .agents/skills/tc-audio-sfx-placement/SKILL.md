---
name: tc-audio-sfx-placement
description: "Positionne et aligne des bruitages (whoosh, hit, swoosh, click, pop) sur les apparitions graphiques, transitions et repères du script. Utiliser quand : Animations de titrage, apparitions de cartes de données, transitions de plans, coupes franches, révélation d'éléments clés."
metadata:
source: track-content-desktop
section: audio
skill_id: audio_sfx_placement
entry_command: "editing-studio catalog search"
---

# Synchronisation d'effets sonores (SFX)

## Intention

Renforcer l'impact visuel et l'attention du spectateur par une ponctuation sonore discrète mais précise, calée à l'image près.

## Quand l'utiliser

Animations de titrage, apparitions de cartes de données, transitions de plans, coupes franches, révélation d'éléments clés.

## Quand ne pas l'utiliser

Ne pas utiliser pour la synthèse vocale (utiliser gemini_tts_voice) ni pour le nettoyage de silences (utiliser audio_silence_cleaner).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio catalog search
track-content-desktop --compact editing-studio skills show audio audio_sfx_placement
```

## Consigne agent

Applique le skill 'Synchronisation d'effets sonores (SFX)' : choisis un effet autorisé déjà disponible ou demandé, cale-le sur l'événement visuel observé et ajuste son niveau à l'écoute pour qu'il soutienne la voix. N'invente pas de média, de licence ou de valeur de gain; préserve le mix et les clips existants.

## Procédure détaillée

# Skill Audio : Synchronisation d'effets sonores (SFX)

## Intention artistique & fonctionnelle
Ce skill traite du placement intentionnel d'effets sonores courts (bruitages d'interface, whooshes cinématiques, impacts subtils, textures analogiques) pour souligner la dynamique visuelle de l'image. Le son doit soutenir le regard sans saturer l'espace acoustique réservé à la voix.

## Typologie des effets sonores
1. **Whoosh / Swoosh** :
   - Usage : Accompagne les entrées/sorties rapides d'éléments textuels, transitions latérales, zooms punch-in.
   - Calage : Synchroniser le pic sonore avec le geste visuel observé et la cadence de la composition.
2. **Impact / Thud doux** :
   - Usage : Arrivée d'un chiffre clé, pose d'une carte encadrée, fin d'un compte à rebours.
   - Calage : Placer l'impact sur le repère visuel observé.
3. **Clics / Taps UI** :
   - Usage : Défilement d'éléments de liste, sélection d'options, surlignage de mots.
   - Calage : Utiliser un repère mot uniquement s'il est présent et fiable; sinon caler l'effet sur l'événement visuel ou le beat vérifié.

## Niveaux et mixage recommandés
- Régler le niveau à l'écoute selon la voix, la musique et le bruitage; ne pas appliquer un niveau fixe à tous les effets.
- Ne jamais laisser un SFX masquer la consonne d'attaque d'une voix off simultanée.
- Ne modifier l'égalisation que si l'outil est disponible et si l'écoute révèle un besoin.

## Pack SFX CC0 local natif (prioritaire)

Avant tout téléchargement externe, utiliser le **Pack SFX CC0 local natif** intégré au Studio :

```text
track-content-desktop --compact editing-studio catalog search --query <whoosh|hit|riser|ui>
track-content-desktop --compact editing-studio sfx preview --id <sfx_id>
```
