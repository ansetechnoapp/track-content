# Portée de la densité de 12 images : méthode image-versus-vidéo, pas un fournisseur

## Contexte

Le 2026-10-08, l’utilisateur a fait remarquer que la convention « 12 images par clip de 8 secondes » ne vaut que pour la préproduction destinée à un générateur image-vers-vidéo. Cette lecture est confirmée par les applications déjà écrites sur pièces : `project/00000002/plan.md` (l. 57) et `project/00000002/users.md` (l. 41) posent la condition « si des clips image-vers-vidéo de 8 secondes sont retenus » et exemptent explicitement une animation HyperFrames faite d’illustrations fixes; `project/00000006` applique 12 repères aux seuls 6 plans héros, le reste (fonds et cartes de données) n’étant pas de l’image-versus-vidéo.

## Symptôme observé

Le fichier autoritaire, `memory/agents/03-video-capcut-medias.md` § « Densité d’images », énonçait la règle sans condition : « Pour chaque clip vidéo de 8 secondes ». L’interface `/tools` affichait en outre un littéral « 12 images + 1 vidéo » pour toute scène, alors que le même composant compte déjà les cartes `FRAME-` réelles.

## Cause confirmée

Une portée décidée au niveau d’un projet n’a jamais été remontée dans le fichier qui possède la règle. C’est une violation de « Une règle, un fichier propriétaire » : la restriction vivait dans `00000002`, l’universalité restait dans `03`, donc chaque nouveau projet relisait la consigne comme universelle et re-décidait la portée par lui-même. Le littéral d’interface reproduisait la même erreur au niveau du code.

## Résolution

- `memory/agents/03-video-capcut-medias.md` § « Densité d’images » : ajout de deux lignes de tête — **Portée** (un clip documenté par des images de repère ordonnées remises à un générateur : Flow, Meta AI ou tout fournisseur équivalent; le déclencheur est la méthode, pas le nom du service) et **Hors portée** (HyperFrames d’illustrations fixes, fonds et cartes de données rendus par le code, titres et formes natifs CapCut; le nombre suit alors le rythme narratif). Les formules chiffrées disent désormais « clip image-vers-vidéo de 8 secondes ».
- Distinction explicite dans la même section : le **chiffre 12 et la cadence** sont liés à l’image-versus-vidéo, alors que la **structure du dossier** (un fichier par clip, repères et prompt vidéo ensemble, images d’un clip jamais présentées comme plusieurs clips) vaut dès qu’un clip est storyboardé, générateur ou non.
- `project/AGENTS.md` (l. 27) : le pointeur renvoie maintenant à `03` comme « seule autorité sur ce chiffre **et sur sa portée** »; aucune duplication de la règle.
- `app/components/project-dossier-panel.tsx` : le libellé par scène est calculé à partir des cartes `FRAME-`/`CLIP-` réellement présentes (« N images de repère + M vidéo »), avec repli explicite « Scène sans carte de prompt »; le titre de groupe ne contient plus le nombre 12.
- `project/00000007/plan.md` (l. 26, 36, date) et `project/00000007/Prompts.md` (l. 11) : condition image-versus-vidéo écrite à l’avance, parce que la direction de ce dossier n’est pas encore arbitrée et pourrait retenir des visuels entièrement rendus par le code.
- Même jour, sur validation explicite de l’utilisateur : les étiquettes de carte de `app/components/project-dossier-panel.tsx` (l. 235) ne nomment plus un fournisseur. `FRAME-` → « IMAGE DE REPÈRE », `CLIP-` → « IMAGE-VERSUS-VIDÉO », autre → « PROMPT ». Le nom du service n’est plus affirmé par l’interface, parce qu’il n’existe dans aucun fichier du dossier : il se décide dans le dossier de production, projet par projet.
- `app/domain/luxury-house-maquette.ts` (l. 190-191) : les anciennes densités ne sont pas effacées, elles sont **datées**. `storyboardNote` porte désormais la mention que 9 repères pour 5 s est la convention en vigueur à la production de ce projet, que l’autorité actuelle (12 repères pour un clip image-vers-vidéo de 8 s) ne s’applique pas rétroactivement, et que les douze images maîtresses sont déjà livrées sous `public/production/luxury-house-maquette`. `animationNote` marque de même « Pika » et son offre gratuite comme fait daté du 20 août 2026, conservé comme historique, non comme consigne.

## Prévention

Énoncer la **condition d’application** dans le fichier propriétaire de la règle, pas dans le projet qui la découvre. Une règle sans portée écrite sera relue comme universelle par le prochain projet. Ne pas conditionner une règle au **nom** d’un service externe : `03` § « Chemins de média réellement exécutoires par un agent » (l. 74) traite déjà Pika, Firefly, Runway, Luma, Flow et Meta AI comme des exemples interchangeables, et l’historique du dépôt part d’une convention Pika. Une règle qui dépendrait de « Flow et Meta AI » serait fausse dès qu’un autre fournisseur est retenu.

Distinguer deux classes de désaccord entre code et consigne, parce que le bon réflexe n’est pas le même : un **libellé qui parle au présent** (combien d’images, quel fournisseur) doit être calculé depuis la donnée du dossier ou devenir neutre, jamais codé en dur; une **donnée qui parle du passé** (un projet déjà produit) reste exacte et se marque comme historique, parce que la rendre conforme à la règle d’aujourd’hui écrirait une affirmation fausse sur des médias qui existent. Aligner mécaniquement une archive sur une règle en vigueur est une perte d’information, pas une correction.

## Validation

Diff relu pour les cinq fichiers modifiés (`memory/agents/03-video-capcut-medias.md`, `project/AGENTS.md`, `app/components/project-dossier-panel.tsx`, `project/00000007/plan.md`, `project/00000007/Prompts.md`), puis pour les deux du second correctif (`app/components/project-dossier-panel.tsx` l. 235, `app/domain/luxury-house-maquette.ts` l. 190-191). `npx eslint` sur `project-dossier-panel.tsx` et `luxury-house-maquette.ts` sort avec le code 0. `pnpm run typecheck` échoue sur quatre erreurs `TS2307` **préexistantes**, toutes dans les copies de staging `native/track-content-desktop/dist-native-2026-10-08-l13*` qui pointent `../../lib/motion-export-canvas.ts`; aucune erreur ne concerne le code modifié. Ces résidus de packaging sont déjà consignés dans [`native-package-l13-profile-migration.md`](./native-package-l13-profile-migration.md). Aucun libellé de code ne contient plus « GOOGLE FLOW » : vérification par `Select-String` sur `app/`, `tools/`, `db/`, `worker/` et `tests/` (le moteur de recherche interne du dépôt renvoyait zéro résultat sur ce terme, y compris sur le présent fichier, donc non concluant à lui seul). `tests/production-workflow.test.mjs` est le seul test touchant `animationNote`, par son propre libellé « fait ».

Aucun fichier de prompts n’a été touché. Les totaux relus dans les dossiers restent conformes à la convention pour leurs clips image-vers-vidéo : `00000003` 9 fichiers / 108 prompts image / 9 prompts vidéo, `00000004` 8 fichiers / 96 prompts image / 8 prompts vidéo, `00000006` 6 fichiers / 72 prompts image / 6 prompts vidéo.

## Limites

- Aucun média ni brouillon CapCut n’a été ouvert ni modifié; ce changement porte sur les consignes, deux documents de dossier, deux libellés d’interface et deux notes d’un projet produit.
- Les nouvelles étiquettes de carte et le rendu réel de `/tools` n’ont pas été observés en navigateur : ESLint et le contrôle de types ne prouvent pas l’affichage. Aucun test automatisé ne vérifie ces libellés.
- Le nom du fournisseur retenu n’est consigné dans aucun fichier de dossier. L’interface est donc neutre, mais elle ne peut pas non plus afficher « le fournisseur de ce projet » : cela exigerait un champ dans `Info.md` ou `plan.md`, un parseur et des tests — choix reporté, pas oublié.
- La mention « historique » dans `luxury-house-maquette.ts` n’a pas été relue dans l’interface web qui affiche ce projet.
