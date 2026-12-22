---
name: tc-jump-cut-silence
description: "Supprime les silences, hésitations et respirations pour dynamiser la prise de parole par ripple edit sans décalage. Utiliser quand : Face-caméra, interview, monologue ou passage d'explication dense nécessitant un tempo percutant."
metadata:
source: track-content-desktop
section: video_montage
skill_id: jump_cut_silence
entry_command: "editing-studio timeline"
---

# Jump Cut dynamique & Resserrement

## Intention

Éliminer les temps morts narratifs et maintenir l'attention continue du spectateur sur le propos.

## Quand l'utiliser

Face-caméra, interview, monologue ou passage d'explication dense nécessitant un tempo percutant.

## Quand ne pas l'utiliser

Ne pas utiliser pour nettoyer uniquement les silences d'une piste voix off sans coupe vidéo (utiliser audio_silence_cleaner).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show video_montage jump_cut_silence
```

## Consigne agent

Applique le skill de montage 'Jump Cut dynamique & Resserrement' sur la sélection. Analyse les silences avec les outils du Studio, propose les coupes pour revue, conserve les respirations expressives et protège les autres pistes. N'applique les coupes qu'après validation des plages ciblées; une variante de rythme n'est utile que si elle est demandée.

## Procédure détaillée

# Skill Montage Vidéo : Jump Cut dynamique & Resserrement

## Intention artistique
Le jump cut dynamique resserre le flux de parole en retirant les respirations excessives, hésitations et silences improductifs. Il confère à la narration un rythme moderne, direct et percutant, typique des formats courts et vidéos explicatives à fort engagement.

## Méthode de découpage et de raccord
1. **Détection du silence :** Utiliser le détecteur du Studio et ses réglages affichés. Il mesure le niveau du fichier source; les mots parlés comme « euh » ne sont pas classés comme silences.
2. **Marge de respiration :** Respecter le paramètre courant « Garder au bord » et écouter les coupes proposées pour éviter les sons tronqués.
3. **Ripple edit :** Prévisualiser et sélectionner les plages à retirer. Ne jamais déplacer les pistes verrouillées; ne pas appliquer si une coupe perturbe un ancrage, une enveloppe ou un ducking existant.
4. **Raccords audio :** Contrôler les coupes à l'écoute; ne pas supposer qu'un fondu est disponible ni en ajouter un qui n'est pas pris en charge.

## Règles de mise en œuvre pour l'agent
- **Préservation des pistes verrouillées :** Ne jamais déplacer un clip situé sur une piste verrouillée.
- **Rythme :** Conserver les pauses expressives et proposer une coupe principale. Comparer deux rythmes seulement si cela est demandé.
- **Vérification :** Contrôler la timeline à la cadence déclarée par la composition et écouter les raccords.
