# Connexion du projet à Obsidian

## Choix appliqués

Le dossier racine `C:\Users\kevin\Allproject\track_content` est le vault Obsidian. Ce choix garde les notes, le code, les analyses et les médias dans un même projet local, sans synchronisation payante.

La configuration versionnée se trouve dans `.obsidian/` :

- nouveaux fichiers Markdown dans `00_PILOTAGE/Inbox` ;
- pièces jointes dans `99_ASSETS` ;
- liens courts et liens Markdown internes mis à jour automatiquement ;
- modèles dans `_templates` ;
- plugins natifs utiles activés : recherche, explorateur, backlinks, tags, propriétés, outline, canvas, modèles et palette de commandes ;
- dossiers techniques lourds exclus des recherches et du graphe, et atténués dans l’explorateur Obsidian, sans suppression sur le disque.

## Rôle dans l’architecture

Obsidian est la couche locale de connaissance et de pilotage éditorial : idées, recherches, décisions, scripts, fiches de production et préparation de publication.

- **Obsidian / Markdown** : contenu éditorial, sources, décisions et documentation lisible par Git.
- **Application / base de données** : données structurées, projets privés, états d’exécution et fonctions de l’application.
- **Dossiers média** : rushs, images, audios et exports lourds.
- **CapCut** : montage vidéo final en 9:16.

Il n’existe pas de synchronisation automatique entre Obsidian et l’application. Un export Markdown peut servir de pont manuel lorsqu’il est nécessaire, mais chaque système garde son propre rôle.

Le cycle éditorial est décrit dans [[00_PILOTAGE/Workflow éditorial|Workflow éditorial]].

## Ce qui n’est pas activé

- Obsidian Sync : inutile pour ce projet local et potentiellement payant ;
- plugins communautaires : aucun besoin pour démarrer ;
- compte ou carte bancaire : aucun ;
- installation d’outils vidéo : aucune, car ce vault ne nécessite pas d’installer un outil.

## Utilisation quotidienne

1. Ouvrir Obsidian : le vault `track_content` doit apparaître dans les vaults récents.
2. Commencer par `00_PILOTAGE/Accueil - Track Content`.
3. Utiliser `Ctrl+P` pour chercher une commande et `Ctrl+O` pour ouvrir une note.
4. Créer une fiche depuis un modèle dans `_templates`.
5. Faire les commits Git depuis un terminal ou l’éditeur de code, pas depuis Obsidian.

## Si le vault doit être rouvert manuellement

Dans l’écran de démarrage, choisir **Open folder as vault**, puis sélectionner :

`C:\Users\kevin\Allproject\track_content`

Ne pas choisir **Create new vault** : cela créerait un second dossier et déconnecterait les notes du code existant. Ne pas choisir **Open vault from Obsidian Sync** : ce projet est prévu pour rester local et gratuit.
