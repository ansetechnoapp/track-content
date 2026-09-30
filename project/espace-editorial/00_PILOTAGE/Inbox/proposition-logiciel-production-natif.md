# Proposition : logiciel natif de production vidéo

Date : 30 septembre 2026  
Statut : proposition de prototype, pas encore une preuve de performance ni une décision irréversible.

## Objectif

Construire une application de bureau qui aide des agents IA à préparer, exécuter et contrôler rapidement des productions vidéo, au moyen de scripts réutilisables et d’outils locaux. La première cible est Windows, car CapCut Desktop et la machine documentée dans le projet sont sous Windows.

L’application web actuelle, ses données, ses dossiers de production et ses projets CapCut restent préservés pendant cette reconstruction. `/studio` reste en échec. Le présent document concerne le nouveau produit natif.

## Pile proposée pour le prototype

| Domaine | Choix de départ | Raison et limite |
|---|---|---|
| Interface de bureau | Rust + `eframe/egui` natif | `eframe` documente les applications desktop natives sous Windows et annonce les licences MIT/Apache. Aucun navigateur intégré n’est requis pour le binaire desktop. `egui` dessine ses contrôles; l’accessibilité, le glisser-déposer et le confort d’une UI de production doivent être évalués sur une tranche réelle. |
| Orchestration | Worker Rust avec ordonnanceur borné | Supervise les processus, journaux, reprises, cache et ressources. Rust ne rend pas FFmpeg ou CapCut plus rapides à lui seul; le gain mesuré dans ce dépôt vient de la suppression d’un encodage vidéo redondant. |
| État des tâches | SQLite pour les projets, tâches et événements; fichiers sur disque pour les médias | Les médias volumineux ne sont pas stockés dans la base. Les recettes et les entrées sont versionnées. |
| Moteurs média | FFmpeg/FFprobe, CapCut, Audacity et HyperFrames appelés par adaptateurs | Garder à chaque outil son rôle établi. Le montage final reste dans CapCut selon les consignes actuelles. |
| Scripts spécialisés | TypeScript/Node pour les outils qui en ont besoin, notamment HyperFrames; Python pour les étapes qui dépendent de bibliothèques audio ou IA | Ces runtimes ne deviennent pas l’orchestrateur générique. Les appels passent par un contrat commun d’entrées, sorties, progression et code de retour. |
| Environnement local constaté | Rust/Cargo 1.90, Visual Studio Build Tools/MSVC 14.44, Windows SDK 10.0.26100; aucun SDK .NET détecté | Vérifié sur ce poste le 30 septembre 2026. C’est une raison pratique de commencer par Rust, pas une comparaison de vitesse entre langages. |

Référence technique du choix d’interface : [documentation `eframe` — exécution native, Windows et licences](https://docs.rs/crate/eframe/latest). WinUI/.NET demeure une alternative si l’intégration ou les contrôles Windows justifient l’installation de son SDK; aucun avantage de rendu vidéo n’en découle.

## Contrat d’exécution des agents

L’agent choisit une recette déclarative et fournit les paramètres connus. Il ne compose pas une commande shell libre. Chaque étape déclare :

- son identifiant et sa version;
- ses entrées obligatoires, facultatives et produites;
- les outils et capacités requis;
- ses dépendances dans le graphe de tâches;
- ses estimations de pointe pour RAM, CPU et disque, ses capacités GPU éventuelles, et ses verrous d’accès exclusif à CapCut;
- ses conditions de reprise, son contrôle de résultat et ses éventuels effets de bord.

Le worker exécute en parallèle les étapes indépendantes dans les limites mesurées de la machine. L’ordonnanceur conserve un plancher de mémoire libre configurable (8192 Mio par défaut dans l’application web actuelle), refuse ou met en file toute tâche dont l’estimation ne tient pas dans le budget et expose les réservations actives. Les écritures CapCut prennent un verrou exclusif sur le brouillon concerné. Les sorties sont mises en cache par empreinte des entrées, de la recette et des versions d’outils. Une étape idempotente terminée ne doit pas être recalculée lors d’une reprise.

La base conserve l’état durable des tâches; les journaux stdout/stderr sont suivis en continu. L’arrêt d’un processus doit aussi arrêter ses descendants. Une interruption ou un redémarrage laisse la tâche reprenable après vérification, au lieu de la déclarer silencieusement terminée.

## Place de l’agent IA

L’agent classe le brief, sélectionne une recette, identifie les médias manquants et remplit un plan structuré. Le worker valide ce plan contre le catalogue des commandes autorisées avant de lancer quoi que ce soit. L’agent n’exécute pas du code arbitraire et ne choisit pas librement des chemins shell.

Le fournisseur de modèle reste interchangeable et ses appels sont comptabilisés séparément du temps local de rendu. Aucun service payant ni ajout de carte bancaire n’est requis. Un modèle local peut être essayé si disponible, mais le CPU et l’absence de GPU dédié empêchent de promettre une génération multimédia locale rapide ou une qualité équivalente aux modèles distants. Si aucun modèle gratuit utilisable n’est disponible, les recettes et les commandes déterministes restent utilisables sans masquer cette limite.

## Recettes pilotées par le type de contenu

Réutiliser `project/TYPOLOGIE_CONTENU_VIDEO.md` comme vocabulaire éditorial de départ; ne pas créer une taxonomie concurrente. Chaque recette combine le type éditorial, l’approche de production, la narration, les médias disponibles et les contraintes de sortie.

La recette décide explicitement si elle doit demander une ressource à l’utilisateur ou si l’agent peut la produire :

| Famille de contenu | Entrée requise en priorité | Ce que l’agent peut préparer |
|---|---|---|
| Tutoriel logiciel | Capture réelle de l’application lorsque l’interface ou les étapes exactes doivent être montrées | Découpage en étapes, titres, annotations et schémas explicatifs |
| Présentation d’un produit ou d’un lieu réel | Images/vidéos réelles si aucune ressource correspondante n’est déjà dans le projet | Titres, légendes, schémas et séquencement |
| Explication de données | Valeurs et éléments à expliquer | Graphiques et cartes de chiffres calculés par script |
| Récit fictif ou conceptuel | Brief et contraintes de continuité | Illustrations ou clips générés ciblés, si un générateur autorisé est disponible |
| Format hybride | Sources réellement disponibles et objectif de chaque scène | Combiner médias du projet et éléments créés, sans générer les plans qui n’en ont pas besoin |

Une recette contient aussi ses contrôles de qualité : durée et format, lisibilité, cohérence entre narration et image, intégrité des pistes CapCut et validation de l’export. La qualité éditoriale ne découle pas du langage de programmation; elle dépend des règles de recette, des sources et du contrôle du résultat.

## Performance : ce qui est établi et ce qui ne l’est pas

Le runner actuel autorise une seule exécution d’agent à la fois, exécute les étapes d’un workflow en série et marque les tâches encore en cours comme échouées après le redémarrage de son service. Ces faits sont visibles dans `tools/agent-script-runner.mjs`. La file durable, le graphe de tâches, la reprise, les verrous par outil et le cache constituent donc les premiers sujets du prototype.

Le temps gagné doit être mesuré par étape et sur des productions comparables. Relever au minimum le temps jusqu’au premier aperçu, la durée totale, les échecs/reprises, le taux de cache, ainsi que CPU et mémoire. Les dossiers existants fournissent trois candidats réels : le tutoriel `00000004`, l’explainer `00000005` et la réaction documentée `00000006`. Aucun pourcentage de gain n’est affirmé avant des mesures comparables.

### Mesure et optimisation vérifiées

Un aperçu borné de `00000005` a été composé depuis ses médias existants, CapCut fermé : 15 s, deux scènes overlay, sortie 1920 × 1080 à 30 i/s. La première version prenait environ 33 s, dépassait la limite (15,667 s), raccourcissait l’audio (14,678 s) et omettait 0–0,40 s. Après réparation des plages et de la durée, `ffprobe` a révélé 447 images à 29,866 i/s moyen. Le script a ensuite été corrigé pour imposer une cadence constante.

Le code encodait chaque intervalle puis réencodait la timeline complète. La composition utilise maintenant un graphe FFmpeg en une passe, avec les horodatages absolus des illustrations. L’ancienne méthode a pris 32,91 s et 31,77 s sur deux exécutions. Trois exécutions du script optimisé ont pris 22,04 s, 19,05 s et 18,89 s; médiane 19,05 s, environ 41 % de moins que la moyenne des deux mesures précédentes. Ces comparaisons portent uniquement sur ce même aperçu de 15 secondes.

`ffprobe` confirme sur les trois nouvelles sorties 15,000 s, H.264 1920 × 1080, 450 images à 30/1 i/s et AAC 15,000 s. `vfrdet` signale 0/449 intervalle irrégulier sur une sortie. La comparaison SSIM avec l’ancien résultat est de 0,9514; les images de repère vérifiées montrent les deux scènes. L’ancienne méthode prolongeait la première illustration d’une image après sa borne. Une quatrième validation à `--limit 35` prend 44,43 s, contient les trois premières scènes, dure 35 s/1 050 images à 30 i/s, et `vfrdet` confirme une cadence constante. Le troisième overlay apparaît à sa fenêtre et disparaît à sa fin déclarée. Ces vérifications concernent ce projet, pas toutes les recettes.

Le FFmpeg installé annonce aussi Intel Quick Sync (`h264_qsv`); un probe d’encodage matériel réussit. Sur le même rendu de 15 s en une passe, trois essais QSV donnent 15,94 s, 19,61 s et 17,96 s; deux essais logiciels directs donnent 18,73 s et 19,21 s. Le QSV est H.264 High, 450 images/30 i/s, 15 s, sans cadence variable; SSIM face à la sortie logicielle : 0,9918. La médiane QSV (17,96 s) n’est que 5 % sous la médiane logicielle (18,97 s), avec des mesures qui se recouvrent. Je garde donc OpenH264 comme choix par défaut tant qu’un essai plus contrôlé, incluant l’usage CPU sous charge, ne montre pas un avantage stable. QSV est une capacité réellement disponible, pas encore un gain de vitesse établi.

Le gain mesuré vient ici du retrait d’un encodage redondant, pas de Rust. Il n’établit pas encore l’apport du nouveau logiciel d’orchestration. Les temps complets du tutoriel `00000004`, de l’explainer `00000005` et de la réaction `00000006` restent à relever.

Les autres historiques ne fournissent pas un corpus de performance comparable : six exécutions enregistrées sont des préflights de 0 à 6,7 s; un rendu HyperFrames d’audit a pris 146,7 s, mais son projet est `audit-hyperframes`, pas une production éditoriale. Les rendus passés du tutoriel et de l’explainer ont des durées de contenu connues, sans temps d’exécution conservé.

Le document machine décrit un HP ProBook avec Intel UHD 620 et sans GPU dédié. Le préflight vidéo du 30 septembre a détecté FFmpeg, FFprobe et OTIO; une ancienne section de l’inventaire marque encore FFmpeg/FFprobe absents. L’encodeur QSV est maintenant vérifié sur ce poste, mais son avantage chronométrique reste incertain.

## Point particulier : HyperFrames et le navigateur

Le service local HyperFrames recherche un exécutable Chromium headless (`tools/hyperframes-render-service.mjs`). La cible proposée supprime le navigateur comme interface de l’application et l’automatisation des interfaces par navigateur; elle conserve ce moteur de rendu en arrière-plan. Si la contrainte signifie qu’aucun Chromium ne doit être lancé, HyperFrames devra être remplacé pour les compositions concernées.

## Étapes proposées

1. Garder la pile Rust/eframe comme cible de prototype et clarifier sa portée dans `AGENTS.md`.
2. Mesurer les étapes complètes des trois productions candidates en sorties temporaires propres; les scripts du tutoriel et de la réaction écrivent actuellement dans leurs chemins fixes.
3. Créer une tranche verticale native : choisir une recette, vérifier ses entrées, produire un plan, exécuter quelques étapes non destructives, reprendre après interruption et présenter le résultat dans l’application.
4. Étendre aux recettes CapCut et aux étapes de rendu après validation du worker.
5. Garder les traitements Node/Python qui sont déjà adaptés; déplacer un traitement média en Rust uniquement si un profil le justifie.

## Contraintes durables

- Budget additionnel : 0 €. Aucun service payant ou ajout de carte bancaire.
- Pas d’interface navigateur ni d’automatisation de navigateur.
- Ne pas supprimer ou migrer automatiquement les projets CapCut, les dossiers Studio ou les données de l’application web existante.
- Ne pas annoncer un gain de performance ou de qualité qui n’a pas été mesuré.
