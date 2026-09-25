# Instructions du projet Track Content

Ce fichier définit les règles de travail applicables au projet `C:\Users\kevin\Allproject\track_content`.

## 1. Priorités absolues

### Budget

- utilisation des scripts par les agents(LLM qui sont des Larges Languages Models, ou « grand modèle de langage ») pour le montage de contenu video en manipulant tous les logiciels utilisé dans le projet via le terminal
- Ne dépenser aucun argent pour ce projet.
- Ne jamais ajouter de carte bancaire à un service.
- Si un service demande un paiement, arrêter l’opération et choisir une solution gratuite vérifiée.

### Périmètre de l’application

- La route `/tools` est la surface prioritaire et le point d’entrée pour les outils, l’automatisation vidéo et CapCut.
- La route `/studio` est déclarée en échec pour la suite du projet. Ne plus y investir de temps et ne pas y ajouter de fonctionnalités.
- Cette décision ne supprime pas `/studio` et ne modifie pas rétroactivement les données ou les projets CapCut existants.

### Automatisation

- Ne jamais utiliser le navigateur ni une automatisation de navigateur pour consulter ou piloter une interface. Lire le code et privilégier les scripts, CLI et API. Si un chemin manque, diagnostiquer le code et créer ou corriger un script adapté; signaler précisément le blocage si aucun chemin sûr n’existe.
- Toujours rechercher une possibilité d’automatisation avant d’effectuer une tâche répétitive.
- Utiliser des scripts, macros, outils de montage ou autres outils appropriés pour automatiser les processus.
- Pour chaque nouvelle production vidéo, réutiliser d’abord les scripts et modèles disponibles. Concevoir les nouveaux scripts en fonction d’un manifeste et de paramètres projet; ne pas figer le titre, l’identifiant, le nombre de scènes ou la durée d’un seul projet dans un outil générique.
- Tout nouveau script vidéo réutilisable doit être ajouté à `package.json`, au registre `tools/agent-script-registry.mjs` et au guide `tools/video-production/README.md`. Après chaque production, transformer les étapes répétables en commande réutilisable et garder les détails créatifs dans le dossier du projet.
- Pour toute tâche de création, d’audit ou de réparation d’un dossier de production, lire `project/AGENTS.md`, `project/Index.md` et la mémoire indiquée dans `memory/index.md` avant d’agir.
- La création de nouveaux projets passe par `tools/project-dossier-manager.mjs`, aussi enregistré comme `project.dossier-create` dans le registre des scripts agents. Ne pas recréer manuellement la paire Studio/CapCut ou le dossier en contournant cet orchestrateur.
- L’agent LLM vérifie l’aperçu et le prochain identifiant, transmet uniquement les faits déjà connus, lance la création, complète les documents du projet puis relance l’audit.
- En cas d’échec ou d’incohérence, diagnostiquer le script et ses contrats, puis corriger le script, son entrée de registre et les consignes concernées avant de reprendre. Ne jamais contourner une garde, forcer un identifiant ou masquer un écart.

### Gestion des dépendances

- Ne jamais utiliser `npm` dans ce projet.
- Utiliser uniquement `pnpm` ou `bun` pour les dépendances, scripts et validations.

## 2. Règles CapCut et vidéo

### Éditeur et ressources

- Utiliser exclusivement CapCut comme éditeur de montage vidéo.
- Ne pas proposer Kdenlive ni un autre logiciel comme éditeur de montage pour ce projet.
- Éviter les importations externes : utiliser uniquement les ressources déjà présentes dans le projet CapCut sélectionné.
- Les outils externes peuvent servir à générer ou convertir des éléments avant le montage, mais le montage final doit être réalisé dans CapCut.

### Export dans le projet courant

- Exporter le résultat dans une nouvelle piste de la timeline du projet CapCut courant.
- Ne pas perturber, écraser, déplacer ou supprimer les pistes déjà existantes.

### Densité d’images

- Pour chaque clip vidéo de 8 secondes, préparer exactement 12 prompts image distincts, un par image de repère du clip.
- Ranger chaque clip/scène dans son propre fichier avec ses 12 prompts image et son prompt vidéo de 8 secondes. Pour N clips, prévoir N fichiers, 12 × N prompts image et N prompts vidéo. Exemple : 9 clips = 9 fichiers, 108 prompts image et 9 prompts vidéo.
- Cette convention remplace les anciennes règles « 9 images pour 5 secondes » et « 120 images par minute ». Calculer le besoin à partir du nombre de clips planifiés de 8 secondes; la durée totale reste une décision de montage.

### Workflow recommandé

- Ne jamais supposer que l’utilisateur veut une vidéo entièrement générée. Avant de produire les médias, proposer plusieurs approches et recommander un mélange adapté au sujet.
- Présenter notamment : démonstration réelle de l’application si une capture source est disponible; titres, formes, schémas et animations natifs de CapCut; images fixes originales avec mouvement de caméra dans CapCut; clips image-vers-vidéo ciblés; approche hybride.
- Pour une formation à un logiciel, privilégier une combinaison de démonstration réelle, d’annotations animées dans CapCut et de schémas simples. Garder la génération vidéo comme option pour les plans où elle apporte une valeur claire, pas comme hypothèse pour tout le montage.
- Les 12 prompts image et le prompt vidéo par clip décrivent le dossier de préproduction; ils n’imposent pas de générer toutes les images ni toute la vidéo avec l’IA.
- Si le concept s’y prête, générer 5 à 10 clips image-vers-vidéo de quelques secondes à partir des images originales du projet; sinon, retenir une approche mêlant démonstration, images et animation native dans CapCut.
- Réaliser ensuite le montage uniquement dans CapCut, au format vertical 9:16.
- Utiliser FFmpeg uniquement pour les conversions ou les contrôles techniques, jamais comme éditeur de montage.
- Utiliser uniquement une musique de la bibliothèque TikTok ou une piste dont la licence autorise l’usage.

## 3. Références techniques et retour d’expérience vidéo

### Préparation obligatoire

- Consulter `OUTILS_VIDEO_OPEN_SOURCE.md` avant de choisir ou d’installer un outil. Ce fichier contient l’analyse de la machine et la liste des outils open source utiles au projet vidéo.

### Capacités de la machine

- Machine analysée : HP ProBook 640 G5, Intel UHD 620, sans carte graphique dédiée, 32 Go de RAM.
- La machine convient au montage vertical simple en 1080p.
- Elle n’est pas adaptée à la génération locale régulière de vidéos IA.

### Vidéo de référence analysée le 20 août 2026

- Durée : environ 61 secondes.
- Format : 576 × 1024, ratio 9:16, 30 fps.
- Sujet : visite subjective d’une cabane dans un arbre.
- Les textes visibles sont incrustés dans les pixels de la copie MP4 ; aucune piste de sous-titres séparée n’a été détectée.
- Pour publier, créer des images originales. Ne pas supprimer le texte de la vidéo d’un autre créateur.

### Prototype local

- Un prototype a été produit avec des images originales assemblées par FFmpeg.
- Ce résultat est utile comme animatic, mais les images fixes avec zooms et transitions produisent encore un effet de diaporama.
- Pour obtenir un mouvement de caméra crédible, utiliser un outil image-vers-vidéo en ligne ou une machine équipée d’un GPU adapté.

### Services gratuits image-vers-vidéo

Options vérifiées le 20 août 2026 :

- **Pika** — <https://pika.art/> : crédits mensuels gratuits, image-vers-vidéo et sortie limitée à 480p selon l’offre affichée. Premier choix à tester.
- **Adobe Firefly** — <https://firefly.adobe.com/> : générations gratuites quotidiennes limitées et possibilité d’utiliser une image comme première image. La disponibilité varie selon le pays et le compte.
- **Runway** — <https://app.runwayml.com/> : 125 crédits gratuits uniques selon l’offre vérifiée, avec watermark sur le forfait gratuit et modèles variables.
- **Luma Dream Machine** — <https://dream-machine.lumalabs.ai/> : crédits gratuits limités, résolution brouillon, watermark et usage non commercial selon l’offre vérifiée.

Ordre recommandé sans budget : Pika, puis Google Flow, puis Runway ou Luma pour quelques essais.

Adobe Firefly n’est pas une solution gratuite fiable à prioriser : les essais ont été instables pour l’import des images, le lancement du rendu et l’export, avec des limites gratuites peu pratiques. Préférer Pika, Google Flow ou une autre solution gratuite vérifiée.

Les offres gratuites et leurs limites peuvent changer. Vérifier la situation au moment de l’utilisation, sans jamais ajouter de carte bancaire.

## 4. Règles de rédaction des prompts vidéo

Tous les prompts vidéo doivent être extrêmement précis et détaillés. Ils doivent décrire :

- la scène de référence ;
- l’identité et la position des personnages ;
- les vêtements et les objets à préserver ;
- les actions dans l’ordre, avec leur durée et leur rythme ;
- les mouvements de caméra ;
- la continuité entre les images ;
- la physique réaliste ;
- les contraintes de cadrage.

Chaque prompt doit aussi interdire explicitement :

- le morphing ;
- les visages ou les mains déformés ;
- l’apparition de nouveaux personnages ou objets ;
- les changements de vêtements ou de décor ;
- les mouvements brusques ;
- les coupes ;
- le texte et les logos ;
- les rénovations instantanées.

Ne jamais utiliser un prompt générique lorsque des détails observables peuvent être indiqués.

## 5. Interface web du projet

Toute image, tout prompt ou tout résultat que l’utilisateur doit consulter, copier ou récupérer doit être disponible depuis l’interface web du projet.

L’interface doit :

- afficher clairement l’image concernée ;
- afficher le nom ou l’étape correspondante ;
- proposer une action de copie ou de téléchargement depuis cette même interface.

Ne pas demander à l’utilisateur de retrouver ces éléments dans un dossier local, un fichier temporaire, une autre conversation ou un outil externe. Les outils externes servent uniquement à la génération ou au montage après récupération depuis l’interface.

## 6. Identité et liaison des projets Studio / CapCut

### Définitions

- Un **projet Studio** est le projet de production actuellement géré dans Track Content. Il possède un titre et un identifiant `projectId`.
- Un **projet CapCut** est un projet local réel de CapCut Desktop contenant sa timeline, ses pistes, ses médias et un identifiant technique `draftId`.
- Un **projet CapCut sélectionné** est le projet CapCut local explicitement choisi par l’utilisateur pour l’opération en cours. Sa sélection ne crée pas de liaison avec un projet Studio.
- Un **projet Studio actif** est le projet Studio actuellement ouvert dans Track Content et qui reçoit les associations et les données de travail de l’interface.
- Une **liaison Studio / CapCut** est une association persistante entre un seul `projectId` et un seul `draftId`. Elle ne copie, ne déplace et ne modifie pas automatiquement le projet CapCut.

### Unicité obligatoire

- Un projet Studio peut être lié à un seul projet CapCut au maximum.
- Un projet CapCut peut être lié à un seul projet Studio au maximum.
- Toute tentative qui viole cette unicité doit être refusée avant la sauvegarde.

### Correspondance exacte des titres

- Une liaison n’est autorisée que si le titre ou l’appellation du projet Studio et celui du projet CapCut sont exactement identiques.
- Ne jamais utiliser un titre similaire, un chemin, une durée, un identifiant seul ou une autre approximation pour établir la correspondance.
- Aucun renommage automatique ne doit contourner cette règle.
- Si les titres diffèrent, bloquer la liaison jusqu’à une correction explicite du titre.

## 7. Mémoire opérationnelle

### Organisation

- La mémoire durable du projet se trouve dans `memory/`.
- Le seul fichier autorisé directement à la racine de ce dossier est `memory/index.md`.
- `memory/index.md` est le point d’entrée obligatoire pour tout agent(LLM).
- ne jamais implémenté ni me parler de droit ou question lié au droit d'un video parce que elles sont déjà connu

### Lecture obligatoire avant certaines actions

Avant toute action concernant CapCut, l’automatisation vidéo, l’interface de production ou une erreur déjà rencontrée :

1. Lire `memory/index.md`.
2. Lire le ou les comptes rendus pertinents dans le dossier daté indiqué par l’index.

### Convention des comptes rendus

- Utiliser le format `memory/YYYY-MM-DD/<slug>.md`.
- Chaque compte rendu doit consigner les faits observés, la cause confirmée, la résolution appliquée, la prévention à conserver et la validation réalisée.
- Après une résolution importante, mettre à jour le compte rendu du jour et ajouter une ligne synthétique dans `memory/index.md`.
- Ne jamais créer de nouvelle mémoire à la racine du projet.
- Ne pas réutiliser l’ancien fichier `MEMOIRE_CAPCUT_COMPARATIF.md`.

### Accès depuis l’interface

- Quand une mémoire est utile à l’utilisateur, l’interface web doit pointer vers `memory/index.md`.
- L’interface doit permettre de copier ou de télécharger son contenu.
- Les outils externes et les fichiers locaux servent à l’exécution, mais ne remplacent pas cette mémoire accessible depuis l’interface.

## 8. Notes brouillonnes et archivage

- Les pensées brouillonnes à nettoyer et organiser avec Obsidian se trouvent dans `C:\Users\kevin\Allproject\track_content\arbreDePenserBroullion`.
- Une note ne doit être archivée qu’après sa mise au propre et son organisation.
- Les notes finalisées doivent être archivées dans `C:\Users\kevin\Allproject\track_content\arbreDePenserBroullion\archived`.

## 9. Architecture React et Redux Toolkit

### État partagé

- Le projet utilise React et Redux Toolkit (`@reduxjs/toolkit` et `react-redux`).
- Utiliser Redux Toolkit pour l’état partagé, la logique métier réutilisable, les slices, les middleware et la gestion ou le cache des données serveur avec RTK Query lorsque c’est pertinent.
- Garder dans `useState` uniquement l’état strictement local et temporaire d’un composant, par exemple l’ouverture d’un panneau ou la valeur momentanée d’un champ.
- Ne pas dupliquer l’état global dans des états locaux de composants.

### Infrastructure Redux

- L’infrastructure Redux client se trouve dans `app/store/` : `store.ts`, `provider.tsx`, `hooks.ts`, les slices de session, workspace, brouillons, préférences locales, Atlas et Motion, ainsi que `api.ts` pour RTK Query.
- Le provider est déjà monté dans `app/layout.tsx`.

### Données réseau et persistance

- Utiliser RTK Query pour les données réseau réutilisables de `/v1`, Studio et les comparaisons de niche.
- Les mutations doivent invalider leurs tags.
- Aucun `fetch` métier ne doit être ajouté directement dans un composant lorsqu’un endpoint RTK Query ou un thunk existant couvre le besoin.
- Utiliser les thunks Redux pour commander `workspace-store.ts` et `idea-draft-store.ts`.
- Ces stores restent les autorités de persistance. Ne pas supprimer D1, IndexedDB, les backups, les retries, le mode hors ligne, `BroadcastChannel` ni la résolution de conflits.
- Un composant ne doit pas écrire à la fois dans Redux et dans le store externe.

### Sérialisation et séparation client / serveur

- Le store Redux doit rester sérialisable.
- Ne jamais y placer `File`, `Blob`, `AbortController`, références DOM/canvas, timers, fonctions, URL temporaires, objets CapCut ou fichiers vidéo.
- Les fichiers et URLs temporaires restent locaux ; Redux ne conserve que leurs métadonnées, identifiants et statuts.
- Toute donnée partagée entre environnements doit passer par Redux : session de navigation, projet sélectionné, arbres, brouillons, états de synchronisation, opérations liées au projet, snapshot Atlas/Motion et historique undo/redo.
- Les états de focus, hover, drag en cours, lecture média et champs non sauvegardés peuvent rester locaux.
- Ne pas importer Redux dans les routes serveur, routes API, services serveur, scripts vidéo, automatisations CapCut ou fonctions du domaine pur.
- Redux est une façade client ; les domaines doivent rester testables et indépendants.

### Tests obligatoires après une migration d’état

Après toute migration d’état, ajouter ou maintenir des tests couvrant :

- la sérialisation ;
- la navigation ;
- le mode hors ligne ;
- les conflits ;
- les sauvegardes différées ;
- l’invalidation RTK Query ;
- l’isolation par `projectId`.
