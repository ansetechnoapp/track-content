---
name: tc-organic-affiliate-sponsor-slot
description: "Insère un slot sponsor/affiliation de 15–25 s hors Hook 0–45 s avec transition narrative et triple divulgation légale. Utiliser quand : Uniquement lorsque monetizationPlan.mode est différent de adsense_only et qu'un sponsor ou lien affilié est prévu."
metadata:
source: track-content-desktop
section: workflow_delivery
skill_id: organic_affiliate_sponsor_slot
entry_command: "creators sponsors summary"
---

# Intégration Organique Sponsor & Affiliation

## Intention

Monétiser proprement sans casser la rétention initiale ni enfreindre les obligations légales de transparence.

## Quand l'utiliser

Uniquement lorsque monetizationPlan.mode est différent de adsense_only et qu'un sponsor ou lien affilié est prévu.

## Quand ne pas l'utiliser

Ne pas utiliser si la vidéo est en mode adsense_only ou pendant le Hook initial (0–45 s).

## Commande CLI d'entrée

```text
track-content-desktop --compact creators sponsors summary
track-content-desktop --compact editing-studio skills show workflow_delivery organic_affiliate_sponsor_slot
```

## Consigne agent

Vérifier le plan de monétisation, placer le slot de 15-25 s après t >= 45 s avec transition narrative et triple divulgation.

## Procédure détaillée

# Intégration Organique Sponsor & Affiliation (`organic_affiliate_sponsor_slot`)

## Objectif & périmètre

Ce skill encadre l'insertion d'un segment sponsor ou d'affiliation dans une vidéo, uniquement lorsque `monetizationPlan.mode != "adsense_only"`. Il protège la rétention du Hook initial (`0–45 s`) et garantit la conformité légale par une triple divulgation.

## Commandes CLI exactes

```text
track-content-desktop --compact creators sponsors summary --project <id>
track-content-desktop --compact editing-studio skills show workflow_delivery organic_affiliate_sponsor_slot
```

## Procédure étape par étape

1. **Vérifier l'éligibilité** : exécuter `creators sponsors summary` et confirmer que `monetizationPlan.mode != "adsense_only"`. Si la vidéo est en `adsense_only`, ne pas insérer de slot sponsor.
2. **Choisir le placement temporel** : interdiction absolue dans le Hook `0–45 s`. Placer le slot après `t >= 45 s`, idéalement au moment d'une transition thématique naturelle, pour une durée stricte de `15–25 s`.
3. **Soigner la transition narrative** : relier le problème abordé dans la vidéo à la solution présentée, sans rupture brutale de ton ni coupure musicale agressive.
4. **Appliquer la triple divulgation légale** :
   - **Orale** : mentionner clairement le partenariat à l'oral.
   - **Écran** : afficher une mention lisible (`Collaboration commerciale` / `Lien affilié`) pendant le slot.
   - **Description** : inclure la divulgation et les liens conformes dans la description.

## Pièges à éviter & critères de vérification

- **Jamais dans les 45 premières secondes** : un sponsor dans le Hook détruit la rétention initiale.
- **Ne pas dépasser 25 secondes** pour un slot organique intégré.
- **Critère de validation** : slot positionné à `t >= 45 s`, durée `15–25 s`, triple divulgation présente.
