---
name: tc-auto-captions-transcript-edit
description: "Génère des sous-titres Whisper natifs stylisés et permet d'éditer le montage vidéo directement depuis la transcription. Utiliser quand : Dès qu'une piste voix off ou facecam doit être sous-titrée automatiquement ou nettoyée par suppression de phrases dans le transcript."
metadata:
source: track-content-desktop
section: text_motion
skill_id: auto_captions_transcript_edit
entry_command: "editing-studio captions generate"
---

# Sous-titres Whisper & Édition par Texte

## Intention

Automatiser le sous-titrage haute lisibilité et le dérushage textuel natif sans script Python ni outil externe.

## Quand l'utiliser

Dès qu'une piste voix off ou facecam doit être sous-titrée automatiquement ou nettoyée par suppression de phrases dans le transcript.

## Quand ne pas l'utiliser

Ne pas utiliser pour la préparation des balises expressives avant synthèse vocale (utiliser audio_expressive_tags) ni pour le nettoyage de silences purs (utiliser audio_silence_cleaner).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio captions generate
track-content-desktop --compact editing-studio skills show text_motion auto_captions_transcript_edit
```

## Consigne agent

Générer les sous-titres natifs via Whisper, appliquer un style lisible hors zone de sécurité et nettoyer les hésitations via transcript-edit.

## Procédure détaillée

# Sous-titres Whisper & Édition par Texte (`auto_captions_transcript_edit`)

## Objectif & périmètre

Ce skill couvre la génération de sous-titres natifs via Whisper (`captions generate` / `captions style`) et l'édition de montage pilotée par la transcription (`transcript-edit show` / `transcript-edit apply`). Il remplace tout script Python ou outil externe de sous-titrage.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio captions generate --project <id> --composition <id>
track-content-desktop --compact editing-studio captions style --project <id> --composition <id> --preset <style_id>
track-content-desktop --compact editing-studio transcript-edit show --project <id> --composition <id>
track-content-desktop --compact editing-studio transcript-edit apply --project <id> --composition <id> --operations <ops_json>
```

## Procédure étape par étape

1. **Générer la transcription horodatée** : lancer `editing-studio captions generate` sur la composition contenant la piste voix off ou facecam.
2. **Nettoyer le montage par le texte** : inspecter le transcript avec `editing-studio transcript-edit show`, repérer les hésitations, répétitions ou phrases superflues, puis appliquer les coupes synchronisées via `editing-studio transcript-edit apply`.
3. **Appliquer le style visuel** : exécuter `editing-studio captions style` pour uniformiser la typographie, le contraste et le positionnement dans la zone de sécurité.
4. **Contrôler la lisibilité** : vérifier avec `editing-studio preview capture` que les sous-titres restent nets sur fond clair comme sur fond sombre et ne masquent aucun élément clé.

## Pièges à éviter & critères de vérification

- **Ne pas sous-titrer avant la coupe des silences majeurs** si un nettoyage audio brut est prévu : faire le dérushage textuel d'abord, puis finaliser le style.
- **Éviter les lignes trop longues** : privilégier des segments courts (1 à 2 lignes max) pour le rythme de lecture.
- **Critère de validation** : tous les clips de sous-titres sont alignés sur l'audio, lisibles sur mobile et hors des marges de sécurité.
