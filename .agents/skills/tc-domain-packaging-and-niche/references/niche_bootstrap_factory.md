<!-- source: track-content-desktop · section: workflow_delivery · skill_id: niche_bootstrap_factory -->

# Usine de Création de Niche en 1 Commande

Prépare et configure une niche complète avec une unique requête déclarative native.

## Intention

Créer une nouvelle niche cohérente, reproductible et prête à être produite, sans script PowerShell.

## Quand utiliser

Lorsqu'une chaîne éditoriale doit être créée ou reconstruite avec son style, ses Niche Skills, son gabarit et son plan de sujets.

## Quand ne pas utiliser

Pour modifier isolément une niche existante, utilisez directement niche-forge style, skills, template ou channel-plan.

## Commande CLI

```text
track-content-desktop --compact niche-forge bootstrap <niche-pack.json>
track-content-desktop --compact editing-studio skills show workflow_delivery niche_bootstrap_factory
```

## Consigne agent

Prépare un seul fichier niche-pack.json conforme à niche-forge-bootstrap-request.v1.schema.json. Vérifie le domaine, le monde visuel et les variations, puis configure les skills, piliers et sujets utiles. Exécute `niche-forge bootstrap niche-pack.json` et contrôle le rapport retourné, sans créer de script PowerShell.

## Procédure détaillée

# Usine de Création de Niche en 1 Commande

## Intention

Créer ou reconstruire une niche Desktop entière à partir d'un seul fichier
`niche-pack.json`. La commande native `niche-forge bootstrap` orchestre la
chaîne Workspace, les références de créateurs, le style, les Niche Skills, le
gabarit de production et le plan éditorial. Elle est idempotente par slug de
chaîne, slug de pilier et titre de sujet : une reprise met à jour les éléments
correspondants au lieu de les dupliquer.

## Préparation en quatre étapes

### 1. Définir la chaîne et son domaine

Dans `channel`, donne un nom clair, un `slug` stable en minuscules et un
`nicheTopic` assez précis pour guider les choix éditoriaux. Choisis
`style.domainArchetype` parmi les domaines reconnus :
`documentary_investigation`, `education_tutorial`, `storytelling_fiction`,
`entertainment_quiz_ranking`, `product_review_comparison`,
`lifestyle_wellness_mindset`, `news_commentary_sports`,
`short_form_vertical` ou `custom`. Pour le cadrage visuel, lance
`editing-studio stage world-list` et choisis un `style.visualGrammar.defaultWorldId`
disponible qui n'est pas déjà attribué à une autre chaîne. Pour le format,
renseigne `channel.targetFormat` (`16:9` ou `9:16`) en cohérence avec la
destination éditoriale.

### 2. Construire un style distinctif et ses variations (Inspiration sans clonage)

Dans `style`, fournis le titre, le statut, l'identité éditoriale, les règles de
rythme, de narration, d'image, de son et de miniature. Choisis trois à cinq
`styleVariations` ayant chacune un `variationId` stable, un titre, un `worldId`
si un monde secondaire est utile, un accent, une ambiance et des formats
préférés/à éviter. Les variations doivent représenter des traitements
visuellement distincts d'une même promesse éditoriale, et non des sujets.
Un style `ready` nécessite deux créateurs sources ou plus (3 créateurs distincts
recommandés via le cache Vision `vision cache-status <channel-id>`, avec au plus
1 mécanisme distinctif repris par créateur dans la Matrice de Surpassement) ; ajoute
`allowSingleCreator: true` seulement si cette exception est intentionnelle.
Avec `autoPopulateSourceCreators` activé, la Forge peut remplir jusqu'à huit
références depuis le dossier d'étude de la chaîne; une synthèse insuffisante
reste en `draft`.

### 3. Brancher les skills et le plan éditorial

Ajoute dans `skills` les consignes réellement spécifiques à la niche et à ses
phases. Pour le skill de phase `visuals`, conserve ses règles et ses contrôles,
puis ajoute `visual_production_director` dans `extendsGlobalSkills` (quatre
références globales au maximum). Ses commandes autorisées doivent exposer la
consultation du directeur visuel et la recommandation adaptée au domaine :
`editing-studio skills show visual_research visual_production_director` et
`editing-studio visual-formats recommend --intent <intent> --domain <domain>`.
Pour le rafraîchissement périodique de la niche (tous les 45 jours, tous les 10
épisodes ou sur nouvel outlier), appuie-toi sur `cloud_vision_inspiration_audit`
et le cache `vision cache-status <channel-id>` — ne relance jamais de dissection
complète sur un épisode courant tant que le cache est à jour.
Déclare ensuite les `pillars` et les `items` utiles; un sujet peut référencer
un pilier par son identifiant ou son slug et une variation par
`styleVariationId`. Les limites sont six lots de références, seize skills,
douze piliers et vingt sujets par requête.

### 4. Exécuter un seul pack et vérifier le rapport

Rassemble `channel`, `style`, `skills`, `pillars`, `items` et, si nécessaire,
`referenceBatches` dans le même objet JSON UTF-8. Vérifie que le JSON n'ajoute
aucune propriété inconnue au niveau racine; les requêtes imbriquées suivent les
contrats Workspace, Niche Forge et Channel Plan correspondants. Enregistre le
fichier sous `niche-pack.json`, puis lance :

```text
niche-forge bootstrap niche-pack.json
```

Le rapport indique l'identifiant et le slug réutilisé/créé, les importations
et suppressions de créateurs, les versions du style et du gabarit, le nombre
de variations, skills, étapes, piliers et sujets, ainsi que les avertissements.
Vérifie particulièrement `createdChannel`, `styleStatus`, `styleVersion`,
`templateStepCount` et les compteurs d'upsert. Relancer la même commande est
prévu pour reprendre le pack; corrige les erreurs signalées puis relance.
N'écris ni ne lance de script PowerShell : la commande native réalise
l'orchestration.

## Contrat et précautions

- Utilise le schéma `niche-forge-bootstrap-request.v1` comme contrat du pack.
- Un slug déjà présent réutilise la chaîne; aucune métadonnée de chaîne
  existante n'est écrasée par une seconde création.
- Les lots de références, la synchronisation externe et la suppression des
  créateurs obsolètes sont optionnels. N'active `pruneStaleCreators` qu'après
  avoir vérifié que la liste de créateurs est correctement synchronisée.
- `restorePreviousChannel` permet de terminer en restaurant la chaîne active
  avant l'opération. Les modifications de style et de plan restent ciblées sur
  la chaîne du pack.
- Une erreur de validation est explicite. Corrige le JSON plutôt que de
  supprimer des champs au hasard ou de contourner un contrôle.
