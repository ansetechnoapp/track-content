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
Inbox → Idée → Classification initiale → Recherche → Script → Dossier project/<id> → Classification finale → Production CapCut → Publication
                 Note source ──────────────────────────────────────────────────────────────────────↗
Après mise au propre : archive de la note brouillon
```

L’archive conserve les originaux après leur mise au propre et leur organisation. Elle ne remplace pas le dossier de production ni le suivi de publication.

## Responsabilités

| Couche | Rôle | Source de vérité |
| --- | --- | --- |
| `project/espace-editorial/` dans Obsidian | idées, recherche, scripts et décisions éditoriales communes | notes liées et versionnées |
| `project/<id>/` | brief, plan, retours, prompts et livrables d’une production donnée | dossier lié à un `projectId` Studio et un `draftId` CapCut |
| `/tools` et services associés | point d’entrée pour automatisation, médias et opérations de production | application et services locaux |
| CapCut | montage final dans le brouillon lié | projet CapCut et export contrôlé |
| `media/`, `analysis/`, `work/` | fichiers intermédiaires ou résultats techniques | fichiers locaux référencés depuis le projet concerné |

## Règles de passage

### 1. Inbox → Idée

Transformer une pensée en promesse et angle original. Utiliser [[project/espace-editorial/_templates/Template - Idée|le modèle d’idée]].

### 2. Idée → Classification initiale

Dès qu'une idée est retenue pour une vidéo, classifier automatiquement son type éditorial, son approche de production et sa forme narrative à partir du brief et des ressources déjà fournies. Marquer cette première lecture comme proposition si des faits manquent; ne pas commencer la recherche ou le script de production avant cette étape. Utiliser [`project/TYPOLOGIE_CONTENU_VIDEO.md`](../../TYPOLOGIE_CONTENU_VIDEO.md).

### 3. Classification → Recherche

Ajouter les sources, la date de consultation et séparer les faits des hypothèses. Utiliser [[project/espace-editorial/_templates/Template - Recherche|le modèle de recherche]]. La recherche peut affiner ou corriger la classification initiale.

### 4. Recherche → Script

Ne conserver dans le script que les éléments vérifiés et les formulations originales. Utiliser [[project/espace-editorial/_templates/Template - Script|le modèle de script]].

### 5. Script → Dossier de production

Créer ou reprendre le dossier de production avec le gestionnaire canonique après vérification du titre exact et de la paire Studio/CapCut. Relier le script éditorial à ce dossier sans déplacer la note source générale.

### 6. Dossier → Classification finale

Avant d'écrire les prompts, de préparer les médias ou de toucher au montage, mettre à jour la classification selon les faits et décisions recueillis : type éditorial, approche de production, forme narrative, approche visuelle et contraintes. En déduire un profil de production et le consigner au début du `plan.md`. Si une direction reste incertaine, distinguer la proposition des faits; demander une décision seulement si elle modifie réellement le plan.

### 7. Classification → Production

Le profil de production guide les ressources, les scènes, les tâches automatisables et le montage final dans CapCut. Garder le plan, les prompts et les médias propres à la production dans `project/<id>/`; rendre les prompts et résultats à récupérer disponibles dans `/tools`.

### 8. Production → Publication

Relire l’export dans CapCut et consigner le statut, le format et la destination confirmée dans les documents du dossier de production correspondant. Le dossier lié reste le point de reprise pour le montage et les informations de publication.

### 9. Brouillon → Archive

Déplacer l’original vers `arbreDePenserBroullion/archived` uniquement après création et vérification de la note organisée.

## Statuts recommandés

- `inbox` : non classé
- `draft` : en rédaction
- `to-verify` : informations ou droits à vérifier
- `ready` : prêt pour l’étape suivante
- `in-production` : production en cours
- `published` : publication contrôlée
- `archived` : conservé comme historique
