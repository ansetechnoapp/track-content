---
name: tc-split-screen-title
description: "Grand titre typographique à fort impact visuel avec révélation cinématique et espacement large. Utiliser quand : Début de vidéo, transition de chapitre, déclaration de thèse."
metadata:
source: track-content-desktop
section: text_motion
skill_id: split_screen_title
entry_command: "editing-studio motion"
---

# Titre cinématique

## Intention

Poser un thème majeur, ouvrir un chapitre ou démarrer la vidéo avec autorité.

## Quand l'utiliser

Début de vidéo, transition de chapitre, déclaration de thèse.

## Quand ne pas l'utiliser

Ne pas utiliser pour comparer deux rushs vidéo côte à côte (utiliser split_screen_ab).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio motion
track-content-desktop --compact editing-studio skills show text_motion split_screen_title
```

## Consigne agent

Applique le skill motion design 'Titre cinématique' pour le titre de cette section et crée une proposition éditable. Préserve les textes approuvés; ne remplace un clip que si demandé ou si un doublon est confirmé. Ajoute une variante seulement si elle est demandée ou utile à une comparaison.

## Procédure détaillée

# Skill Motion Design : Titre cinématique

## Intention artistique
Le titre cinématique impose une présence forte. Inspiré des génériques de films et documentaires modernes, il utilise un lettrage généreux, un espacement maîtrisé (tracking) et un mouvement lent et majestueux.

## Chorégraphie du mouvement
1. **Révélation (0.5s - 0.7s) :** Apparition progressive par démasquage ou expansion d'espacement des lettres (tracking reveal).
2. **Phase de maintien (2.0s - 3.5s) :** Dérive imperceptible (subtle drift de 2 à 3 pixels) pour garder la vie sans distraire de la lecture.
3. **Transition de sortie (0.4s) :** Fondu enchaîné vers le sujet ou glissement latéral coordonné avec la première coupe de plan.

## Règles de mise en œuvre pour l'agent
- **Texte existant :** Préserver les sous-titres et textes approuvés. Ne retirer ou transformer un clip que si son remplacement est demandé ou si un doublon du même contenu est confirmé.
- Privilégier une graisse lourde (Bold / Extra Bold / Black).
- Veiller à ce que le titre ne masque pas les visages ou actions clés du plan sous-jacent.
- Produire une proposition principale; ajouter une variante uniquement si elle est demandée ou si elle permet une comparaison utile.
