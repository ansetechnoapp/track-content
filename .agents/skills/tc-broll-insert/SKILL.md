---
name: tc-broll-insert
description: "Recherche et incruste des plans de coupe illustratifs (B-roll) sur une piste supérieure pour imager les concepts énoncés. Utiliser quand : Mention de faits précis, données chiffrées, lieux, démonstrations concrètes ou transition de thème."
metadata:
source: track-content-desktop
section: video_montage
skill_id: broll_insert
entry_command: "editing-studio timeline"
---

# Incrustation B-roll contextuel

## Intention

Rompre la monotonie d'un plan continu et apporter des preuves visuelles ou métaphores concrètes.

## Quand l'utiliser

Mention de faits précis, données chiffrées, lieux, démonstrations concrètes ou transition de thème.

## Quand ne pas l'utiliser

Ne pas utiliser pour rechercher de nouveaux médias sur Internet (utiliser web_media_research_router ou search_stock_video_public).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show video_montage broll_insert
```

## Consigne agent

Applique le skill de montage 'Incrustation B-roll contextuel' sur ce segment. Cherche des médias pertinents dans les sources autorisées et disponibles, ajuste le cadrage et préserve les pistes existantes. Propose un choix principal; une alternative est facultative si elle apporte une comparaison utile.

## Procédure détaillée

# Skill Montage Vidéo : Incrustation B-roll contextuel

## Intention artistique
L'incrustation B-roll enrichit visuellement le propos en illustrant concrètement ce qui est raconté. Elle transforme une explication abstraite en expérience visuelle tangible, en évitant l'usure de l'attention causée par un plan unique.

## Méthode de sélection et de calage
1. **Source et licence :** Choisir exclusivement des médias disponibles dans la bibliothèque du projet ou issus de sources vérifiées à licence libre (CC0 / domaine public / autorisations du dossier de production).
2. **Durée et tempo :** Choisir une durée qui laisse comprendre l'image et suit le rythme du récit; ne pas appliquer de durée fixe.
3. **Piste supérieure :** Placer le clip sur une piste vidéo d'overlay disponible, en laissant la piste principale intacte en arrière-plan.
4. **Transition d'entrée/sortie :** Choisir un raccord compatible avec les outils disponibles et l'énergie de la scène.

## Règles de mise en œuvre pour l'agent
- **Cohérence esthétique :** Vérifier l'harmonie des teintes, du grain et du ratio d'aspect (16:9 ou 9:16) avec le plan principal.
- **Choix :** Proposer un plan principal pertinent. Ajouter une alternative seulement si elle est demandée ou fournit un contraste utile.
- **Respect du son maître :** Le clip B-roll doit être muet ou avoir sa piste audio coupée pour préserver l'intelligibilité de la narration principale.
