---
name: tc-subject-mask-behind-reframe
description: "Détoure le sujet principal en ONNX local, applique des effets corporels Behind People et recadre intelligemment en 9:16. Utiliser quand : Quand un titre ou halo doit passer derrière un personnage (Behind People), ou pour convertir une séquence 16:9 en 9:16 centré sur le sujet."
metadata:
source: track-content-desktop
section: video_montage
skill_id: subject_mask_behind_reframe
entry_command: "editing-studio subject-mask probe"
---

# Détourage Sujet IA, Behind People & Auto-Reframe

## Intention

Isoler un orateur ou sujet sans fond vert pour placer titres/effets derrière lui et décliner le montage en Shorts/Reels.

## Quand l'utiliser

Quand un titre ou halo doit passer derrière un personnage (Behind People), ou pour convertir une séquence 16:9 en 9:16 centré sur le sujet.

## Quand ne pas l'utiliser

Ne pas utiliser pour une miniature YouTube 1280x720 (utiliser thumbnail_studio_subject_cutout) ni pour un simple zoom punch-in (utiliser punch_in_zoom).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio subject-mask probe
track-content-desktop --compact editing-studio skills show video_montage subject_mask_behind_reframe
```

## Consigne agent

Sonder et extraire le masque sujet ONNX local, appliquer les effets Behind People si demandé et exécuter l'auto-reframe 9:16.

## Procédure détaillée

# Détourage Sujet IA, Behind People & Auto-Reframe (`subject_mask_behind_reframe`)

## Objectif & périmètre

Ce skill exploite le détourage sujet ONNX local (`subject-mask`), les effets corporels et l'effet **Behind People** (`subject-fx`) ainsi que le recadrage intelligent 16:9 → 9:16 (`auto-reframe`) pour décliner une vidéo en Shorts/Reels centrés sur l'orateur.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio subject-mask probe --project <id> --composition <id> --clip <clip_id>
track-content-desktop --compact editing-studio subject-mask extract --project <id> --composition <id> --clip <clip_id>
track-content-desktop --compact editing-studio subject-fx apply --project <id> --composition <id> --clip <clip_id> --effect <fx_json>
track-content-desktop --compact editing-studio auto-reframe run --project <id> --composition <id> --aspect 9:16
```

## Procédure étape par étape

1. **Sonder le clip cible** : vérifier avec `editing-studio subject-mask probe` que le sujet est détectable proprement et que le modèle ONNX local est prêt.
2. **Extraire le masque sujet** : lancer `editing-studio subject-mask extract` pour générer le cache de détourage sur le segment voulu.
3. **Appliquer l'effet Behind People ou corporel** : utiliser `editing-studio subject-fx apply` pour placer un titre, un halo ou un arrière-plan stylisé derrière le sujet détouré.
4. **Décliner en format vertical** : si une version Shorts/Reels est demandée, exécuter `editing-studio auto-reframe run` pour suivre automatiquement le sujet en 9:16.

## Pièges à éviter & critères de vérification

- **Ne pas lancer `extract` sur un clip de 10 minutes d'un bloc** : cibler uniquement les plans où l'effet Behind People est réellement utilisé.
- **Vérifier les bords du détourage** : contrôler avec `preview capture` qu'il n'y a pas de halo parasite sur les cheveux ou les mains.
- **Critère de validation** : le sujet reste net au premier plan, le texte Behind People est lisible et le cadrage 9:16 garde le visage dans le tiers supérieur.
