# Consignes du dossier `project/`

## Rôle et périmètre

Ce dossier est le registre local des projets de réalisation de contenu. Chaque dossier immédiatement sous `project/` représente un projet de production et correspond à un seul projet Studio Track Content. Tout projet Studio actif doit avoir un seul projet CapCut local lié. La relation normale est donc :

`dossier local ↔ projectId Studio ↔ draftId CapCut`

Le nombre de dossiers-projets doit correspondre au nombre de projets Studio enregistrés, archivés compris. Archiver un projet ne supprime pas son dossier. Un Studio archivé peut temporairement n’avoir aucun CapCut si le brouillon lié a disparu hors de Track Content; inscrire cette exception dans `Info.md` et `Index.md` jusqu’à son remplacement explicite. Les projets CapCut non liés ne sont pas des projets de ce registre et ne doivent pas être comptés comme tels.

Ces consignes complètent le fichier [`../AGENTS.md`](../AGENTS.md). Avant une opération sur Studio, CapCut ou l’automatisation vidéo, lire aussi [`../memory/index.md`](../memory/index.md) et le compte rendu pertinent. La décision d’organisation déjà consignée est dans [`../memory/2026-09-12/studio-capcut-project-organization.md`](../memory/2026-09-12/studio-capcut-project-organization.md).

## Fichiers et responsabilités

- `Index.md` est le point d’entrée : il inventorie chaque dossier, indique l’état de sa liaison et donne les identifiants nécessaires pour le retrouver. Le mettre à jour après toute création, liaison, correction ou archivage.
- `Info.md` est tenu par l’agent. Y consigner les faits confirmés : identifiant du dossier, titre exact, `projectId`, `draftId`, format, type de contenu, destination, état et date du dernier contrôle. Marquer les inconnues `À renseigner`; ne jamais les deviner. Distinguer clairement un fait observé d’une hypothèse.
- `plan.md` contient le plan de production du projet : objectif, public, format, étapes/scènes, ressources, livrables, décisions en attente et progression. Garder les décisions confirmées séparées des propositions; ne cocher une étape qu’après vérification observable.
- `Prompts.md` contient les prompts prêts à copier, les références, les étapes de génération et les contraintes de continuité. Les prompts et résultats que l’utilisateur doit récupérer doivent aussi être consultables et copiables dans l’interface `/tools`.
- Pour une production vidéo découpée en clips/scènes, `Prompts.md` reste la page d’entrée. Il faut un fichier distinct par clip/scène; chaque fichier contient exactement 12 descriptions de prompts image pour un clip de 8 secondes, puis son prompt vidéo correspondant. Ainsi, 9 clips donnent 9 fichiers de scène, 108 descriptions de prompts image et 9 prompts vidéo. Ne jamais présenter les images d’un clip comme plusieurs clips, ni séparer son prompt vidéo de ses images. Les fichiers de scène sont numérotés dans `Prompts/Scenes/`; les documents communs sont dans `Prompts/`. Mettre à jour le sommaire et rendre chaque fichier consultable, copiable et téléchargeable depuis `/tools`.
- Cette convention décrit la préproduction; elle n’impose pas de générer toutes les images ni toute la vidéo. Proposer plusieurs modes de réalisation avant la production et recommander une approche hybride adaptée au sujet.
- `users.md` appartient à l’utilisateur pour ses avis et remarques sur le travail. L’agent le lit avant de travailler et conserve les propos et leur intention. Il ne les reformule pas, ne les traduit pas et ne les supprime pas. Une maintenance est permise seulement pour organiser les notes sans en changer le sens : garder les formulations d’origine, le contexte et les dates; ne pas fusionner des avis distincts. Ne pas y écrire de compte rendu de l’agent.
- Les noms de dossier sont des identifiants locaux, pas des titres. Ils forment une suite numérique immuable : `00000001`, `00000002`, `00000003`, etc. Pour créer un dossier, prendre le plus grand numéro entre le compteur « dernier identifiant attribué » de `Index.md` et les noms numériques déjà utilisés à la racine, puis ajouter 1; afficher au moins huit chiffres avec des zéros initiaux. Ne jamais calculer le numéro par le nombre de dossiers, combler un trou, réutiliser un numéro archivé ou renommer un dossier à partir d’un titre. Si la suite dépasse huit chiffres, garder le nombre entier et augmenter la largeur. Mettre à jour le compteur dans `Index.md` après chaque attribution.

Les seuls fichiers directement à la racine de `project/` sont `AGENTS.md` et `Index.md`; chaque dossier-projet contient `Info.md`, `plan.md` et `users.md`, puis ses éventuels livrables organisés.

## Identité, liaison et rapprochement

- Utiliser les identifiants persistants (`projectId` et `draftId`) pour reconnaître des projets déjà liés. Le nom du dossier, la proximité des titres, un chemin, une durée ou une ressemblance ne prouvent jamais une correspondance.
- Le titre Studio et le titre CapCut doivent être strictement identiques pour toute liaison. Chaque `projectId` et chaque `draftId` ne peuvent figurer que dans une seule liaison. Respecter les contrôles du domaine et du gestionnaire existants; ne pas écrire directement dans D1 pour contourner ces contrôles.
- Avant toute création, inventorier les dossiers, les projets Studio (actifs et archivés) et l’inventaire CapCut, puis vérifier les identifiants et titres. Préparer l’écart dossier ↔ Studio ↔ CapCut avant d’agir.
- Attribution initiale des dossiers historiques sans métadonnées : trier les projets Studio non encore représentés par `created_at` croissant, puis par `projectId` croissant en cas d’égalité; les attribuer aux dossiers numériques disponibles dans l’ordre croissant. Noter dans `Info.md` qu’il s’agit d’une attribution de migration, pas d’un lien antérieur observé. Faire cette attribution une seule fois; ensuite, le `projectId` inscrit dans `Info.md` est la référence et les dossiers ne sont jamais renumérotés.
- Si un dossier n’a pas de projet Studio, son titre exact doit d’abord être confirmé dans `Info.md`. Réutiliser un projet CapCut existant uniquement s’il est disponible, non lié et porte exactement ce titre. Sinon, créer le brouillon CapCut puis le projet Studio lié avec le gestionnaire central de projets de `/tools` ou le script `pnpm run project:dossiers -- create --title "Titre exact"`.
- Si un projet Studio existe sans dossier, créer son dossier avec un nouvel identifiant local et recopier dans `Info.md` son `projectId`, son titre exact et son unique `draftId` CapCut vérifié. Ne pas créer un autre Studio ou CapCut pour le même projet.
- En cas de titre absent, correspondance incertaine, doublon, projet CapCut déjà lié, inventaire indisponible ou état distant/local contradictoire : arrêter le rapprochement concerné et demander la décision nécessaire. Ne rien renommer, supprimer, archiver, déplacer ou remplacer automatiquement.
- Une création CapCut réussie suivie d’un échec de liaison Studio est une opération incomplète à reprendre avec la même tentative; ne pas relancer une création qui ferait un doublon. Conserver et terminer la liaison via le gestionnaire existant.

## Automatisation

- Les agents LLM ne doivent jamais utiliser le navigateur ni l’automatisation de navigateur pour interagir avec les applications ou services du projet. Lire le code et utiliser les scripts, CLI et API; créer ou corriger un script si le chemin nécessaire manque.

### Export CapCut des scènes produites par scripts

- Pour ajouter à CapCut des clips rendus localement, utiliser `tools/capcut-production-export.mjs` depuis son entrée `capcut.production-export` du registre des scripts agents. Ne pas modifier les JSON du brouillon depuis un autre script ou une commande ad hoc.
- Pour préparer rapidement ce manifeste depuis les fichiers d’un projet, utiliser `tools/create-capcut-manifest.mjs` (entrée `video.capcut-manifest`). Il lit l’identité de `Info.md`, mesure chaque MP4 avec `ffprobe` et produit la liste ordonnée des clips; les fichiers sources doivent rester dans le dossier du projet.
- L’exporteur accepte un nombre quelconque de clips, avec durées variables, tant que le total correspond au manifeste. Il prend en charge le schéma 360000, le format vertical 9:16 en 1080 × 1920 à 30 i/s, et l’identité exacte du titre, du `projectId` et du `draftId` de `Info.md`.
- CapCut doit être fermé. Le manifeste et les caractéristiques réelles des MP4 sont vérifiés; le canevas CapCut doit correspondre. Le service copie les médias dans le dossier interne du brouillon et ajoute une piste après la fin de la timeline existante. Il préserve les pistes, segments et médias déjà présents, met à jour les miroirs et métadonnées avec snapshots et restauration en cas d’échec. Toute garde qui échoue arrête l’export; ne jamais la contourner ni forcer un identifiant.
- Suivre les exemples réutilisables de `tools/video-production/README.md`. Ne pas copier un manifeste d’un autre projet sans régénérer son identité et ses chemins.
- L’inspecteur `capcut_split.py` peut signaler qu’aucun adaptateur n’est enregistré pour une version d’application donnée. Cela ne permet pas de contourner l’adaptateur avec une écriture directe : le service de production ci-dessus constitue le contrat dédié et vérifie sa propre compatibilité de schéma. Si son contrat échoue, corriger le service, le registre et ces consignes avant de reprendre.
- Un aperçu Remotion sert au contrôle visuel; il ne doit pas être présenté comme un export natif CapCut. L’export MP4 final demandé depuis CapCut reste à effectuer dans l’éditeur.

Le script `tools/project-dossier-manager.mjs` est le point d’entrée canonique pour créer un nouveau projet complet. Il fournit `audit`, `preview` et `create`. La commande de création exige le titre exact, calcule l’identifiant suivant à partir du compteur d’`Index.md` et des dossiers réellement présents, puis crée ou reprend le brouillon CapCut, le projet Studio lié, les fichiers de base et la ligne d’index. L’identifiant est calculé : ne pas demander au script de sauter vers un numéro arbitraire. Ainsi, `00000007` est attribué automatiquement quand le plus grand numéro déjà consommé est `00000006`; des trous ne sont jamais comblés.

Le script prépare un canevas générique, pas un projet « maison dans la forêt » par défaut. L’agent peut transmettre les informations déjà connues avec `--category`, `--subject`, `--niche`, `--editorial-line`, `--content-type`, `--format`, `--style`, `--audience`, `--promise`, `--channel` et `--generator`. Une fois la création terminée, il relit le brief et `users.md`, puis complète `Info.md`, `plan.md` et `Prompts.md` avec les faits du projet. Les inconnues restent « À préciser »; ne pas inventer de format, d’outil ou de direction créative. `users.md` reste vierge et appartient à l’utilisateur. En cas de reprise après interruption, relancer la même commande avec le même titre et les mêmes informations.

Le script précontrôle les trois registres, crée CapCut avant Studio, reprend une liaison partielle et met à jour les fichiers locaux et `Index.md`. Il passe par les API locales et le service CapCut, jamais par une écriture SQL directe. Le prochain chargement normal de `/tools` récupère le projet Studio depuis l’API et le met en cache dans l’espace de travail.

### Routine obligatoire de l’agent LLM

Ce script est l’outil d’orchestration destiné à un agent LLM qui a lu les consignes et comprend le brief. Avant de l’exécuter, l’agent vérifie le titre demandé, lit les remarques dans `users.md` si le projet existe déjà, lance `preview`, vérifie l’identifiant annoncé et les correspondances exactes, puis choisit les options correspondant uniquement aux faits connus. Il lance `create`, complète les informations spécifiques que le canevas générique ne peut pas déduire, et termine par `audit`.

Le script est aussi inscrit sous `project.dossier-create` dans `tools/agent-script-registry.mjs`; l’audit est `project.dossier-audit`. Si une création échoue ou si l’audit trouve un écart, l’agent ne contourne pas le contrôle et ne relance pas une création aveuglément. Il lit l’erreur, inspecte le code et l’état d’opération, corrige le gestionnaire, le registre ou ces consignes si le défaut est confirmé, puis reprend avec le même titre et les mêmes métadonnées et vérifie à nouveau la parité. Le script est une CLI locale et ne bloque pas techniquement un lancement manuel; ces consignes définissent son usage prévu par l’agent LLM.

L’outil `/tools` « Dossiers et prompts » lit `Info.md`, `plan.md`, `Prompts.md`, les documents de préparation dans `Prompts/`, les fichiers de scène dans `Prompts/Scenes/`, et `users.md` via `tools/project-dossier-server.mjs` sur le port local `8790`. `pnpm run dev` démarre ce service. Si l’application seule est lancée avec `pnpm run dev:app`, lancer aussi `pnpm run project:dossier-server`. L’interface permet de consulter, copier et télécharger chaque étape, chaque prompt image et chaque prompt vidéo; elle permet aussi de saisir les remarques dans `users.md` et refuse d’écraser une version modifiée ailleurs. Le service expose les seuls documents du dossier et n’accepte d’écriture que dans `users.md`.

Utiliser `pnpm` ou `bun`; jamais `npm`.

Commandes disponibles :

- `pnpm run project:dossiers -- audit` — contrôle lecture seule.
- `pnpm run project:dossiers -- preview --title "Titre exact"` — prévisualise le prochain identifiant et les ressources à créer.
- `pnpm run project:dossiers -- create --title "Titre exact"` — crée le prochain projet avec son canevas générique ou reprend la tentative enregistrée.
- Ajouter uniquement les options de brief connues, par exemple `--subject "..." --format "Vidéo verticale 9:16" --generator "Google Flow"`.

Ne pas créer de deuxième projet si une paire Studio/CapCut et son dossier existent déjà sous le titre demandé. En cas de titre en double, liaison incertaine, projet ouvert dans CapCut ou inventaire incomplet, arrêter avant toute création. Si une opération est interrompue, relancer la même commande et le même titre; ne pas supprimer l’état de reprise dans `work/project-dossier-operations/` avant résolution.

## État de départ vérifié le 24 septembre 2026

- Deux dossiers existent : `00000001` et `00000002`; leurs `Info.md`, `plan.md` et `users.md` étaient vides.
- La base D1 locale contient deux projets Studio, `0911` et `2`. Leurs liaisons enregistrées pointent vers deux projets CapCut de même titre exact; les `draftId` sont consignés dans `Index.md`.
- L’inventaire CapCut local contient 20 projets. Ce total n’est pas le nombre de projets du registre : seuls les brouillons liés aux projets Studio comptent pour la correspondance.
- Attribution initiale fixée par ordre de création Studio : `00000001` → `0911` (créé le 20 septembre 2026), puis `00000002` → `2` (créé le 24 septembre 2026). C’est une convention de migration déterministe, car les dossiers étaient vides; ce n’est pas une preuve d’un ancien lien. L’état visible du navigateur n’a pas pu être contrôlé pendant cet audit.

## Convention du projet `00000003`

- Titre Studio = titre CapCut : `Maison dans la forêt`; leurs identifiants vérifiés sont dans `00000003/Info.md` et `Index.md`.
- Catégorie : création IA · architecture / construction; Google Flow produit les images et clips, CapCut sert au montage final.
- `00000003/Prompts.md` est le sommaire; `00000003/Prompts/` contient les guides communs et `Prompts/Scenes/` un fichier par clip. Pour `00000003`, chacun des neuf fichiers de scène regroupe 12 prompts image pour 8 secondes et son prompt vidéo de 8 secondes. Les choix non fournis par l’utilisateur restent des propositions modifiables.
- `00000003/users.md` est vierge et appartient à l’utilisateur. Le lire avant toute modification du plan ou des prompts.
- La durée et la destination ne sont pas confirmées. Ne pas inventer de durée ou de canal dans le brief final.
