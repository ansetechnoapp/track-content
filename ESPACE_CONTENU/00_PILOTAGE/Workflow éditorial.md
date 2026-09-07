---
type: workflow
project: track-content
status: active
created: 2026-08-28
budget: 0 EUR
tags:
  - projet/track-content
  - pilotage/workflow
---

# Workflow éditorial

## Cycle d’une idée

```text
Inbox → Idée → Recherche → Script → Production → Publication
                                      ↓
                         Archive de la note brouillon
```

L’archive conserve les originaux après leur mise au propre. Elle ne remplace pas le suivi de publication.

## Responsabilités

| Couche | Rôle | Source de vérité |
| --- | --- | --- |
| Obsidian / `.md` | idées, sources, décisions, scripts et checklists | notes liées et versionnées |
| Application / BDD | données structurées, projets privés et états d’exécution | application et services associés |
| `media/`, `analysis/`, `work/` | fichiers lourds et résultats techniques | fichiers locaux référencés par une note |
| CapCut | montage et export vidéo final | projet CapCut et export contrôlé |

## Règles de passage

### 1. Inbox → Idée

Transformer une pensée en promesse et angle original. Utiliser [[_templates/Template - Idée|le modèle d’idée]].

### 2. Idée → Recherche

Ajouter les sources, la date de consultation et séparer les faits des hypothèses. Utiliser [[_templates/Template - Recherche|le modèle de recherche]].

### 3. Recherche → Script

Ne conserver dans le script que les éléments vérifiés et les formulations originales. Utiliser [[_templates/Template - Script|le modèle de script]].

### 4. Script → Production

Référencer les assets et leurs licences. Le montage final se fait uniquement dans CapCut ; FFmpeg reste réservé aux conversions et contrôles techniques.

### 5. Production → Publication

Relire l’export sur mobile et remplir la checklist de droits, de format et de métadonnées. Utiliser [[_templates/Template - Publication|le modèle de publication]].

### 6. Brouillon → Archive

Déplacer l’original vers `arbreDePenserBroullion/archived` uniquement après création et vérification de la note organisée.

## Statuts recommandés

- `inbox` : non classé
- `draft` : en rédaction
- `to-verify` : informations ou droits à vérifier
- `ready` : prêt pour l’étape suivante
- `in-production` : production en cours
- `published` : publication contrôlée
- `archived` : conservé comme historique
