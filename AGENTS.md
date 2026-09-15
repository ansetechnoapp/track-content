1 - inmportant ,je ne dépenserais aucun sous dans ce projet , tous simplement parce que j'ai pas d'argent
2 - Le fichier OUTILS_VIDEO_OPEN_SOURCE.md contient l'analyse de la machine et la liste des outils open source utiles au projet vidéo. Il doit être consulté avant de choisir ou d'installer un outil.
3-  pour réaliser ou généré une video de 5 seconds, il faut 9 images qui illustre chaque détaille et positionnement de la scéne donc pour une video d'une minute, il faut 120 images.
4- Pense toujours à l'automatisation quand tu travailles. 
5- Utilise des outils pour automatiser les processus, comme les scripts, les macros, les outils de montage, etc.
La route `/studio` est déclarée en échec pour la suite du projet : ne plus y investir de temps ni ajouter de nouvelles fonctionnalités sur cette surface.
La route `/studio` est déclarée en échec pour la suite du projet : ne plus y investir de temps ni ajouter de nouvelles fonctionnalités sur cette surface.
La route `/studio` est déclarée en échec pour la suite du projet : ne plus y investir de temps ni ajouter de nouvelles fonctionnalités sur cette surface.
## Découvertes du projet — 20 août 2026

3 - La machine est adaptée au montage vertical 1080p simple, mais pas à la génération locale régulière de vidéos IA : HP ProBook 640 G5, Intel UHD 620 sans carte graphique dédiée, 32 Go de RAM.

4 - La vidéo de référence analysée dure environ 61 secondes, est en 576×1024 (9:16) à 30 fps et montre une visite subjective d'une cabane dans un arbre. Les textes visibles sont incrustés dans les pixels de la copie MP4 ; il n'y a pas de piste de sous-titres séparée. Pour publier, créer des images originales plutôt que supprimer le texte de la vidéo d'un autre créateur.

5 - Un prototype local a été produit avec des images originales générées puis assemblées par FFmpeg. Le résultat est utile comme animatic, mais des images fixes avec zooms/transitions donnent encore un effet de diaporama. Pour un mouvement de caméra crédible, il faut un outil image-vers-vidéo en ligne ou une machine équipée d'un GPU adapté.

6 - Options image-vers-vidéo gratuites en ligne vérifiées le 20 août 2026 :
   - Pika — https://pika.art/ : offre gratuite avec crédits mensuels, image-vers-vidéo et sortie limitée à 480p selon l'offre affichée ; premier choix à tester.
   - Adobe Firefly — https://firefly.adobe.com/ : générations gratuites quotidiennes limitées ; permet d'utiliser une image comme première image d'une vidéo. La disponibilité peut varier selon le pays et le compte.
   - Runway — https://app.runwayml.com/ : 125 crédits gratuits uniques ; watermark sur le forfait gratuit et modèles disponibles variables.
   - Luma Dream Machine — https://dream-machine.lumalabs.ai/ : crédits gratuits limités ; résolution brouillon, watermark et usage non commercial sur l'offre gratuite.

7 - Ordre recommandé sans budget : Pika, puis Google Flow, puis Runway ou Luma pour quelques essais. Adobe Firefly n'est pas retenu comme solution gratuite fiable pour ce projet. Ne jamais ajouter de carte bancaire ; si un service demande un paiement, arrêter et choisir une autre option. Les offres gratuites et leurs limites peuvent changer.

8 - Workflow recommandé : générer 5 à 10 clips image-vers-vidéo de quelques secondes avec les images originales du projet, puis réaliser le montage vidéo uniquement dans CapCut en 9:16. FFmpeg peut servir aux conversions ou contrôles techniques, mais pas au montage. Utiliser uniquement une musique de la bibliothèque TikTok ou une piste dont la licence autorise l'usage.

9 - Gestion des dépendances et scripts : ne jamais utiliser `npm` dans ce projet. Les seuls gestionnaires autorisés sont `bun` et `pnpm`.

10 - Éditeur de montage vidéo : utiliser uniquement CapCut. Ne pas proposer Kdenlive ni un autre logiciel comme éditeur de montage pour ce projet.

11 - Les pensées brouillonnes à nettoyer et organiser avec Obsidian se trouvent dans `C:\Users\kevin\Allproject\track_content\arbreDePenserBroullion`. Une fois organisées, les notes doivent être archivées dans `C:\Users\kevin\Allproject\track_content\arbreDePenserBroullion\archived`. Ne pas archiver une note avant sa mise au propre et son organisation.

## Retour d'expérience — 28 août 2026

12 - Adobe Firefly n'est pas un bon choix pour générer des vidéos gratuitement dans ce projet : les essais ont été instables pour l'import des images, le lancement du rendu et l'export du fichier, avec des limites gratuites peu pratiques. Ne pas le prioriser ; préférer Pika, Google Flow ou une autre option gratuite vérifiée, sans jamais ajouter de carte bancaire.

## Règle d’interface du projet

13 - Pour ce projet, toute image, tout prompt ou tout résultat que l’utilisateur doit consulter, copier ou récupérer doit être disponible depuis l’interface web du projet. L’interface doit afficher clairement l’image concernée, son prompt associé et son nom ou son étape, avec une action de copie ou de téléchargement depuis cette même interface. Ne pas demander à l’utilisateur de retrouver ces éléments dans un dossier local, un fichier temporaire, une autre conversation ou un outil externe. Les outils externes ne servent qu’à l’étape de génération ou de montage après la récupération depuis l’interface.

## Définitions et règle d’identité des projets Studio / CapCut

- Un **projet Studio** est le projet de production actuellement géré dans Track Content. Il porte son propre titre et son propre identifiant `projectId`.
- Un **projet CapCut** est un projet local réel de CapCut Desktop contenant sa timeline, ses pistes, ses médias et son identifiant technique `draftId`.
- Un **projet CapCut sélectionné** est le projet CapCut local explicitement choisi par l’utilisateur pour l’opération en cours. Sa sélection ne crée pas de liaison avec un projet Studio.
- Un **projet Studio actif** est le projet Studio actuellement ouvert dans Track Content et qui reçoit les associations et les données de travail de l’interface.
- Une liaison Studio / CapCut est une association persistante entre un seul `projectId` et un seul `draftId`. Elle ne copie pas, ne déplace pas et ne modifie pas automatiquement le projet CapCut.
- **Règle obligatoire et infranchissable :** un projet Studio peut être lié à un seul projet CapCut au maximum, et un projet CapCut peut être lié à un seul projet Studio au maximum. Toute tentative de liaison qui viole cette unicité doit être refusée avant la sauvegarde.
- **Règle obligatoire sur l’appellation :** un projet CapCut ne peut être lié à un projet Studio que si leurs titres ou appellations sont exactement identiques. Aucun rapprochement par titre similaire, chemin, durée, identifiant seul ou autre approximation n’est autorisé. Aucun renommage automatique ne doit contourner cette règle ; si les titres diffèrent, la liaison doit être bloquée jusqu’à une correction explicite du titre.

## Règle de rédaction des prompts vidéo

14 - Tous les prompts vidéo doivent être extrêmement précis et détaillés. Ils doivent décrire clairement la scène de référence, l’identité et la position des personnages, les vêtements et objets à préserver, les actions dans l’ordre avec leur durée et leur rythme, les mouvements de caméra, la continuité entre les images, la physique réaliste et les contraintes de cadrage. Ils doivent aussi préciser les éléments interdits : morphing, visages ou mains déformés, nouveaux personnages ou objets, changements de vêtements ou de décor, mouvements brusques, coupes, texte, logos et rénovations instantanées. Ne jamais utiliser un prompt générique lorsque des détails observables peuvent être indiqués.

## Mémoire opérationnelle obligatoire

15 - La mémoire durable du projet est organisée dans `memory/`. Le seul fichier autorisé directement à la racine de ce dossier est `memory/index.md` ; il constitue le point d’entrée obligatoire pour tout agent. Avant toute action concernant CapCut, l’automatisation vidéo, l’interface de production ou une erreur déjà rencontrée, lire `memory/index.md`, puis le ou les comptes rendus pertinents dans le dossier daté indiqué par l’index.

16 - Les comptes rendus suivent la convention `memory/YYYY-MM-DD/<slug>.md`. Ils doivent consigner les faits observés, la cause confirmée, la résolution appliquée, la prévention à conserver et la validation réalisée. Après une résolution importante, mettre à jour le compte rendu du jour et ajouter une ligne synthétique dans `memory/index.md`. Ne pas créer de nouvelle mémoire à la racine du projet et ne pas réutiliser l’ancien fichier `MEMOIRE_CAPCUT_COMPARATIF.md`.

17 - Quand une mémoire est utile à l’utilisateur, l’interface web doit pointer vers `memory/index.md` et permettre de copier ou télécharger son contenu. Les outils externes et les fichiers locaux servent à l’exécution, mais ne remplacent pas cette mémoire accessible depuis l’interface.

## État React et Redux Toolkit

18 - Le projet utilise React et Redux Toolkit est installé (`@reduxjs/toolkit` et `react-redux`). Utiliser Redux Toolkit pour l’état partagé de l’application, la logique métier réutilisable, les slices, les middleware et la gestion/cache des données serveur avec RTK Query lorsque c’est pertinent. Garder dans `useState` uniquement l’état strictement local et temporaire d’un composant (par exemple l’ouverture d’un panneau ou la valeur momentanée d’un champ), afin d’éviter de dupliquer l’état global.

19 - L’infrastructure Redux client se trouve dans `app/store/` : `store.ts`, `provider.tsx`, `hooks.ts`, les slices de session, workspace, brouillons, préférences locales, Atlas et Motion, ainsi que `api.ts` pour RTK Query. Le provider est déjà monté dans `app/layout.tsx`.

20 - Utiliser RTK Query pour les données réseau réutilisables de `/v1`, Studio et les comparaisons de niche. Les mutations doivent invalider leurs tags. Aucun `fetch` métier ne doit être ajouté directement dans un composant lorsqu’un endpoint RTK Query ou un thunk existant couvre le besoin.

21 - Utiliser les thunks Redux pour commander `workspace-store.ts` et `idea-draft-store.ts`. Ces stores restent les autorités de persistance : ne pas supprimer D1, IndexedDB, les backups, les retries, le mode hors ligne, BroadcastChannel ni la résolution de conflits. Un composant ne doit pas écrire à la fois dans Redux et dans le store externe.

22 - Le store Redux doit rester sérialisable. Ne jamais y placer `File`, `Blob`, `AbortController`, références DOM/canvas, timers, fonctions, URL temporaires, objets CapCut ou fichiers vidéo. Les fichiers et URLs temporaires restent locaux ; Redux ne conserve que leurs métadonnées, identifiants et statuts.

23 - Toute donnée partagée entre environnements doit passer par Redux : session de navigation, projet sélectionné, arbres, brouillons, états de synchronisation, opérations liées au projet, snapshot Atlas/Motion et historique undo/redo. Les états de focus, hover, drag en cours, lecture média et champs non sauvegardés peuvent rester locaux.

24 - Ne pas importer Redux dans les routes serveur, routes API, services serveur, scripts vidéo, automatisations CapCut ou fonctions du domaine pur. Redux est une façade client ; les domaines restent testables et indépendants.

25 - Après toute migration d’état, ajouter ou maintenir un test pour la sérialisation, la navigation, le hors-ligne, les conflits, les sauvegardes différées, l’invalidation RTK Query et l’isolation par `projectId`. Utiliser uniquement `pnpm` ou `bun` pour les validations et dépendances.

## Décision de périmètre — 11 septembre 2026

26 - La route `/studio` est déclarée en échec pour la suite du projet : ne plus y investir de temps ni ajouter de nouvelles fonctionnalités sur cette surface.
27 - La route `/tools` devient la surface prioritaire et le point d’entrée de tout le travail à venir concernant les outils, l’automatisation vidéo et CapCut.
28 - Cette décision est une décision de périmètre ; elle ne supprime pas `/studio` et ne modifie pas rétroactivement les données ou les projets CapCut existants.
