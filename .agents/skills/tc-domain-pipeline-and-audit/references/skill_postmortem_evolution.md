<!-- source: track-content-desktop · section: workflow_delivery · skill_id: skill_postmortem_evolution -->

# Post-Mortem & Évolution des Skills

Transforme les retours post-épisode en correctifs ciblés (timeline, skills projet, skills globaux ou gaps benchmark).

## Intention

Capitaliser sur chaque épisode produit pour améliorer durablement les skills sans dépasser le budget de mission.

## Quand utiliser

En fin de production ou après une revue qualité pour router les reçus d'erreurs et promouvoir les bonnes pratiques.

## Quand ne pas utiliser

Ne pas utiliser en cours de montage actif pour corriger un clip isolé (utiliser directement les commandes timeline).

## Commande CLI

```text
track-content-desktop --compact active-planner receipts
track-content-desktop --compact editing-studio skills show workflow_delivery skill_postmortem_evolution
```

## Consigne agent

Lire les reçus active-planner, appliquer le batch de revue et router chaque enseignement vers la bonne cible en respectant le budget 6 000 octets.

## Procédure détaillée

# Post-Mortem & Évolution des Skills (`skill_postmortem_evolution`)

## Objectif & périmètre

Ce skill structure la boucle d'amélioration continue après chaque épisode produit. Il transforme les reçus d'exécution (`active-planner receipts`), les rapports Vision acceptés (`vision show`) et les retours de revue en actions ciblées selon une matrice de routage stricte, tout en maintenant le `MissionPacket` sous le plafond de `6 000` octets.

## Commandes CLI exactes

```text
track-content-desktop --compact active-planner receipts --project <id>
track-content-desktop --compact active-planner apply-review-batch --project <id> --batch <batch_json>
track-content-desktop --compact project-skills upsert --project <id> --skill <skill_json>
track-content-desktop --compact project-skills promote --project <id> --slug <slug>
track-content-desktop --compact editing-studio skills edit --section <section> --action update --id <skill_id>
track-content-desktop --compact benchmark gaps upsert --gap <gap_json>
track-content-desktop --compact vision apply <mission-id>
```

## Procédure étape par étape

1. **Collecter les reçus** : exécuter `active-planner receipts` pour lister les frictions, erreurs récurrentes ou écarts constatés pendant l'épisode.
2. **Appliquer le batch de revue** : regrouper les corrections validées (et les P0/P1 Vision en une seule étape) et les appliquer via `active-planner apply-review-batch` ou `vision apply`.
3. **Router chaque enseignement selon la matrice** :
   - Erreur ponctuelle sur un plan → `timeline_fix` (correction directe sur la composition).
   - Règle spécifique au projet → `project-skills upsert` (origine `agent_discovered`).
   - Règle réutilisable sur la chaîne → proposition humaine (jamais promue automatiquement sans accord humain ou preuve sur 2 épisodes).
   - Amélioration d'un skill global → `editing-studio skills edit`.
   - Manque outil/capacité détecté → vérifier d'abord l'absence de doublon puis `benchmark gaps upsert`.
4. **Contrôler le budget** : vérifier que le `MissionPacket` généré reste strictement `<= 6 000` octets.

## Pièges à éviter & critères de vérification

- **Ne pas promouvoir un détail ponctuel** en skill global ni muter `niche_style` / `niche_skill` automatiquement.
- **Critère de validation** : chaque reçu est routé vers une cible unique et le budget mission reste `<= 6 000` octets.
