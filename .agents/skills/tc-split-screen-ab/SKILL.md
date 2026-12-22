---
name: tc-split-screen-ab
description: "Juxtapose deux plans synchronisés avec masque ou volet pour comparer deux états ou montrer cause et effet. Utiliser quand : Comparaison avant/après, action + réaction, tutoriel avec résultat en direct, double perspective."
metadata:
source: track-content-desktop
section: video_montage
skill_id: split_screen_ab
entry_command: "editing-studio timeline"
---

# Split Screen comparatif (Double plan)

## Intention

Permettre au spectateur de visualiser simultanément deux perspectives, un avant/après ou une réaction.

## Quand l'utiliser

Comparaison avant/après, action + réaction, tutoriel avec résultat en direct, double perspective.

## Quand ne pas l'utiliser

Ne pas utiliser pour un titre typographique sur écran scindé (utiliser split_screen_title).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show video_montage split_screen_ab
```

## Consigne agent

Applique le skill de montage 'Split Screen comparatif' sur les clips sélectionnés. Vérifie qu'ils expriment une comparaison utile, puis choisis un agencement adapté aux sujets et aux informations à garder lisibles. Préserve la piste audio voulue; n'ajoute pas de seconde composition sans besoin.

## Procédure détaillée

# Skill Montage Vidéo : Split Screen comparatif (Double plan)

## Intention artistique
Le split screen juxtapose deux actions ou états au même instant temporel. Il invite le spectateur à comparer, comprendre un rapport de cause à effet ou observer deux points de vue complémentaires sans avoir à alterner sans cesse par des coupes répétitives.

## Méthode de composition et de masque
1. **Géométrie de découpe :** Choisir les proportions après inspection des deux images et de leur importance; garder les informations principales lisibles.
2. **Synchronisation d'action :** Si les deux plans partagent une action reliée (ex: clic et résultat écran), aligner avec précision les timecodes de déclenchement.
3. **Cadrage interne :** Réajuster l'offset horizontal ou vertical de chaque vidéo dans son cadre respectif afin que les sujets soient parfaitement centrés dans leur portion d'écran.
4. **Gestion de l'audio :** Préserver la piste audio voulue et ne mélanger deux sources que si le résultat est maîtrisé à l'écoute.

## Règles de mise en œuvre pour l'agent
- Préparer une composition principale. N'ajouter une variante que si elle est demandée ou utile à une comparaison.
- **Lisibilité globale :** Éviter les surcharges d'informations textuelles par-dessus les fenêtres divisées.
