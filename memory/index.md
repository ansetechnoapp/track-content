# Mémoire opérationnelle du projet

> Point d’entrée unique pour les erreurs, leurs causes confirmées, les solutions et les contrôles de prévention.

## Règle de lecture

Avant toute modification concernant la production vidéo, CapCut ou l’interface d’automatisation :

1. Lire ce fichier.
2. Ouvrir le compte rendu du ou des jours concernés.
3. Vérifier que la solution reste compatible avec l’état actuel de la machine et de CapCut.
4. Après résolution d’un nouvel incident, compléter le compte rendu du jour et ajouter une ligne dans cet index.

Le dossier `memory/` ne contient aucun autre fichier directement à sa racine. Les dossiers datés utilisent le format `YYYY-MM-DD` et regroupent les comptes rendus de la journée.

## Référentiel des incidents résolus

| Date | Domaine | Incident / décision | Référence |
|---|---|---|---|
| 2026-09-03 | CapCut / comparatif A-B | Taille affichée `0.0B`, ouverture impossible, chemins longs, entrée d’index incomplète, doublon et miniature héritée du modèle ; nouveau rythme 61 s avec alternance toutes les 3 s, accroche protégée par une piste basse réellement vide, migration sûre et invalidation des anciens brouillons. | [Compte rendu CapCut du 3 septembre 2026](./2026-09-03/01-capcut-comparatif.md) |
| 2026-09-03 | Motion design / export local | Ajout du preset maison 5 s avec texte cinétique, trajectoires maison/personnage, timeline de battements, prompt copiable/téléchargeable et marge de capture calibrée ; contrôle FFprobe à 4,962 s sur 5 s visées. | [Compte rendu CapCut du 3 septembre 2026](./2026-09-03/01-capcut-comparatif.md) |
| 2026-09-04 | Motion design / vidéo réelle | Remplacement de la scène synthétique par la vidéo locale d’une femme comparant deux maisons, masquage des textes gravés, deux questions exactes animées et export WebM 720×1280 contrôlé à 4,981 s. | [Compte rendu vidéo réelle du 4 septembre 2026](./2026-09-04/01-video-reelle-femme-maisons.md) |
| 2026-09-04 | CapCut / intro motion réelle | Option réutilisable dans le comparateur : import local du WebM, intro de 0 à 5 s sur une troisième piste vidéo, accroche CapCut non dupliquée, puis création vérifiée d’un nouveau brouillon 61 s sans toucher aux anciens. | [Compte rendu vidéo réelle du 4 septembre 2026](./2026-09-04/01-video-reelle-femme-maisons.md) |
| 2026-09-04 | Interface / composeur A-B | Refonte progressive : suivi sticky, six étapes pilotées, une seule étape détaillée visible, timeline contenue et shell mobile compact sans débordement horizontal global. | [Compte rendu interface du 4 septembre 2026](./2026-09-04/02-comparateur-interface.md) |
| 2026-09-05 | Interface / shell studio | Sidebar desktop rendue fixe au viewport avec largeur réservée au contenu ; navigation mobile conservée dans le flux. | [Compte rendu sidebar fixe du 5 septembre 2026](./2026-09-05/sidebar-fixe.md) |
| 2026-09-05 | Interface / outil Guide | Suppression de la page « Guide du parcours », de son entrée Outils, de son lien de sauvegarde et de ses anciennes routes dédiées. | [Compte rendu suppression du Guide du 5 septembre 2026](./2026-09-05/guide-retire.md) |
| 2026-09-05 | Interface / Motion Studio | Refonte variant 3 validée : bibliothèque repliable, scene active, beats cliquables et inspecteur contextuel ; 119 tests, lint, typecheck et interactions navigateur réussis sans changer le moteur métier. | [Compte rendu refonte Motion Studio du 5 septembre 2026](./2026-09-05/motion-studio-refonte.md) |
| 2026-09-05 | Interface / Transitions CapCut | Refonte réelle validée : vocabulaire recentré, garde-fous visibles et colonne droite reconstruite avec inspecteur, actions et activité ; vraies images avant/après extraites localement des médias CapCut. | [Compte rendu refonte Transitions CapCut du 5 septembre 2026](./2026-09-05/transitions-capcut-refonte.md) |
| 2026-09-05 | Vérification interface / build | Route locale contrôlée après redémarrage de la pile : navigation entre raccords et aperçus 360×640 fonctionnels, aucune image cassée ni overlay d’erreur, build et 122 tests validés. | [Compte rendu refonte Transitions CapCut du 5 septembre 2026](./2026-09-05/transitions-capcut-refonte.md) |
| 2026-09-05 | Interface / shell et en-têtes du studio | Sidebar principale, contexte projet unique, statut D1 inline, progression issue des étapes réelles, hiérarchie H1 corrigée et en-têtes d’outils compacts ; build et 122 tests validés. | [Compte rendu shell et en-têtes du 5 septembre 2026](./2026-09-05/shell-header-refonte.md) |
| 2026-09-05 | Interface / sélecteur de projet | Bouton « Projet actif » compacté et désolidarisé des bords de la navbar avec monogramme, hiérarchie statut/titre/métadonnées, états clavier et grille mobile ; build, typage et contrats de navigation validés. | [Compte rendu du sélecteur de projet du 5 septembre 2026](./2026-09-05/project-switcher-navbar.md) |
| 2026-09-05 | Interface / navbar contextuelle et Atlas | Actions propres à Idée, Production, Opérations, Motion, Atlas et aux cinq outils complémentaires rendues dans une barre adaptée à la surface active ; thème clair/sombre persistant ; correction de la hauteur du workspace Atlas embarqué ; build, lint, typecheck et contrats de navigation validés. | [Compte rendu navbar contextuelle du 5 septembre 2026](./2026-09-05/navbar-contextuelle.md) |
| 2026-09-05 | Interface / application des barres par page | Les variantes issues des captures réelles sont appliquées à leurs composants : hiérarchie d’actions, menus secondaires, séparation contexte/actions dans les zones libres, compteur Capture libre, étapes import/traitement, garde-fou Transitions, workflow six étapes et responsive sans débordement global ; build et lint ciblé validés. | [Complément du compte rendu navbar contextuelle](./2026-09-05/navbar-contextuelle.md) |
| 2026-09-05 | Interface / thème Motion | Correction de la rupture visuelle où le shell clair entourait encore un workspace Motion entièrement sombre ; la coque Motion suit maintenant le thème clair, tandis que le canvas conserve la palette sombre de la scène ; build, lint, typecheck et 123 tests validés. | [Compte rendu navbar contextuelle du 5 septembre 2026](./2026-09-05/navbar-contextuelle.md) |
| 2026-09-05 | Interface / gestionnaire de projets | Modal étendue à 100 % du viewport, page arrière verrouillée sur `html` et `body`, bascule Grille/Liste, six cartes par ligne sur grand écran, mode liste compact en deux lignes, paliers responsive et corps défilant ; build et contrats ciblés validés. | [Compte rendu du gestionnaire plein écran du 5 septembre 2026](./2026-09-05/modal-projets-plein-ecran.md) |
| 2026-09-05 | Interface / modal carte de brouillon | Modal « Nouvelle carte » rendu par portail au-dessus de toute l’interface, de `0,0` à 100 % du viewport, avec fond opaque et thème conservé ; défilement de `html` et `body` verrouillé pendant l’édition puis restauré. | [Compte rendu du modal de carte de brouillon plein écran du 5 septembre 2026](./2026-09-05/modal-carte-brouillon-plein-ecran.md) |
| 2026-09-05 | Interface / bibliothèque CapCut Paroles et humains | Première séparation entre inventaire CapCut réel, espaces speech locaux et historique d’écriture ; cette architecture a ensuite été supprimée par le recentrage radical du 6 septembre. | [Compte rendu initial de la bibliothèque CapCut](./2026-09-05/paroles-projets-capcut.md) |
| 2026-09-05 | Interface / Inbox de brouillons | Nouvelle surface `Brouillons` avant `Idée` : cartes globales, éditeur Markdown sécurisé, champs typés, sources, pièces jointes locales de 25 Mo, révisions D1, import/export, fusion et promotion vers l’arbre de pensée ; build, lint, typecheck et 130 tests validés. | [Compte rendu Inbox de brouillons du 5 septembre 2026](./2026-09-05/idea-drafts-inbox.md) |
| 2026-09-05 | Interface / actions Inbox et commandes similaires | Corbeille rendue explicite et réversible, filtre `deletedAt` corrigé, restauration et messages ajoutés ; menus elliptiques clarifiés, actions Atlas/CapCut inactives ou destructives corrigées et confirmées ; build, typecheck, lint ciblé et 139 tests validés. | [Complément du compte rendu Inbox de brouillons](./2026-09-05/idea-drafts-inbox.md) |
| 2026-09-05 | Interface / copie locale Inbox | Le rejet IndexedDB de la file `cacheQueue` ne remonte plus en `Unhandled Promise Rejection` ; D1 reste accessible, l’Inbox affiche une copie locale limitée et réessaie sa réparation. | [Compte rendu du rejet local de l’Inbox du 5 septembre 2026](./2026-09-05/browser-drafts-unhandled.md) |
| 2026-09-05 | Interface / chargement et notification du comparateur | Blocage causé par l’attente IndexedDB avant `hydrated`, puis alerte locale ouverte à tort ; hydratation D1 indépendante, réparation automatique bornée, statut compact indiquant ce qui reste disponible et ouverture automatique réservée aux conflits ; build, navigateur et 133 tests validés. | [Compte rendu du comparateur bloqué du 5 septembre 2026](./2026-09-05/comparateur-chargement-bloque.md) |
| 2026-09-05 | Interface / sélecteur de projets liés | Zone de cases uniforme et répétitive ; résumé des liens, retraits rapides, recherche titre/niche/format, métadonnées, déduplication par identifiant et groupes dépliables pour les projets homonymes ; typecheck, lint ciblé, build et diff validés. | [Compte rendu du sélecteur de projets liés du 5 septembre 2026](./2026-09-05/draft-project-picker.md) |
| 2026-09-05 | Interface / vue note Markdown | Refonte du mode `Vue note` en espace plein écran éditable : titre intégré, corps `contentEditable`, aller-retour sûr DOM/Markdown vers `bodyMarkdown`, raccourcis Markdown, collage texte, sauvegarde silencieuse et Échap à deux niveaux ; typecheck, build et 9 tests Inbox validés. | [Compte rendu vue note Markdown du 5 septembre 2026](./2026-09-05/vue-note-markdown.md) |
| 2026-09-06 | Interface / carte de brouillon | Correction de la carte Inbox : déplacement haut/bas intégré sans superposition, hauteur vide supprimée, tags absents non rendus, textes et contrôles agrandis, source vide et doublon clarifiés ; typecheck, lint ciblé, build et 5 tests Inbox validés. | [Compte rendu carte de brouillon du 6 septembre 2026](./2026-09-06/carte-brouillon-ui.md) |
| 2026-09-06 | Interface / thème Opérations | L’ancien espace Opérations embarqué gardait une palette sombre littérale en mode clair ; ses couleurs consomment maintenant des tokens `--live-*` et une palette claire cohérente avec le shell ; build, typage, lint ciblé et 11 tests de navigation validés. | [Compte rendu du thème Opérations du 6 septembre 2026](./2026-09-06/theme-operations.md) |
| 2026-09-06 | Audit senior / vue note Markdown | Correction automatique de deux pertes potentielles de saisie dans une note vide ou sur une ligne vide, remplacement de l’aperçu `<img>` non optimisé et ajout de contrats de régression ; typecheck, lint sans avertissement, build et 9 tests validés. | [Audit senior vue note Markdown du 6 septembre 2026](./2026-09-06/vue-note-markdown-audit.md) |
| 2026-09-06 | Interface / projets dupliqués | Migration legacy rendue idempotente par empreinte canonique, identifiants de récupération déterministes, bibliothèque Production redondante supprimée, ouverture de fiche dédoublonnée et 8 copies identiques archivées ; 5 projets actifs restants, build et 142 tests validés. | [Correction des projets dupliqués du 6 septembre 2026](./2026-09-06/projets-doublons.md) |
| 2026-09-06 | CapCut / Paroles et humains | Recentrage radical sur les brouillons CapCut réels : état indexé par `draftId`, création atomique depuis un rush, badge après `apply` vérifié, V1 alias CapCut, migration des 10 espaces speech, conservation de la preuve `speech-human`/sauvegarde `0826` sans réassociation, audit senior des routes legacy, du rollback, de l’empreinte source et des écritures croisées, puis bibliothèque réduite à un bandeau de sélection compact pour laisser la place au travail inférieur. | [Compte rendu du recentrage CapCut du 6 septembre 2026](./2026-09-06/paroles-projets-capcut-recentrage.md) |

## Format obligatoire d’un compte rendu quotidien

Chaque compte rendu doit rester factuel et suivre cette structure :

- **Contexte** : projet, version, action tentée et date.
- **Symptôme observé** : ce que l’utilisateur ou le contrôle a réellement montré.
- **Cause confirmée** : preuve technique, sans supposition présentée comme un fait.
- **Résolution** : changement effectué et fichiers concernés.
- **Prévention** : règle que l’automatisation doit appliquer à l’avenir.
- **Validation** : test, ouverture dans CapCut ou contrôle de fichier qui confirme la résolution.
- **Limites / risques** : ce qui reste manuel, indicatif ou soumis aux droits d’utilisation.

## Règles de gouvernance

- `memory/index.md` est le seul index global et la seule entrée directe du dossier `memory/`.
- Une note quotidienne ne remplace pas `AGENTS.md` : `AGENTS.md` donne les règles permanentes, la mémoire conserve les incidents et les preuves opérationnelles.
- Ne pas effacer un incident résolu : corriger ou compléter son compte rendu pour conserver l’historique.
- Ne pas marquer une solution comme validée sans preuve reproductible.
- Les nouvelles notes doivent utiliser un nom descriptif en minuscules avec des tirets.
