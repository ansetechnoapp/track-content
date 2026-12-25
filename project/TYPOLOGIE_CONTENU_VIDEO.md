# Typologie du contenu vidéo — Track Content

Liste de référence des types et catégories de contenu vidéo du projet, vérifiée dans le code le 27 septembre 2026. Sources : `app/domain/content-production.ts`, `app/domain/content-media.ts`, `app/domain/motion-template-catalog.ts` et les compositions HyperFrames sous `app/domain/*-hyperframes/`.

## 1. Types de contenu éditoriaux

Champ « Type de contenu » d'un projet Studio.
Source : `PRODUCTION_CONTENT_TYPES` (`app/domain/content-production.ts`, L268-275). Six types fixes; l'interface Studio permet aussi des types personnalisés stockés dans les préférences (`customProductionTypes`, `app/store/preferences-slice.ts`).

1. Tutoriel
2. Démonstration
3. Transformation avant / après
4. Récit documentaire
5. Test comparatif
6. Réaction documentée

Les types personnalisés sont ajoutés depuis l'interface Studio; ils ne font pas partie des six valeurs fixes.

## 2. Formats de diffusion

Source : `PRODUCTION_FORMATS` (`app/domain/content-production.ts`, L277).

1. Vidéo verticale 9:16
2. Short 9:16
3. Vidéo longue 16:9

## 3. Niches thématiques

Source : `PRODUCTION_NICHES` (`app/domain/content-production.ts`, L260-266), extensibles via `customProductionNiches`.

1. Rénovation et restauration
2. IA pratique
3. Code et projets numériques
4. Enquête et décryptage
5. Finance pédagogique

## 4. Classification v4 par média (`app/domain/content-media.ts`)

### 4.1 Origine des segments (`MediaOriginSegment`, L21-23)

- **source-existante** — détails (`EXISTING_SOURCE_DETAILS`, L124) : brut, reposte, compilation, spiral-hypnose, histoire.
- **source-ia** — détails (`AI_SOURCE_DETAILS`, L125) : trouvée ailleurs, créée par toi.

Résumé calculé en lecture seule (`MediaOriginSummary`, L90) : `unclassified` (à classer) / `original` (contenu original) / `reused` (contenu réutilisé) / `hybrid` (hybride — exige une source réutilisée et une création pour le projet).

### 4.2 Surfaces (`MediaSurface`, L9)

Où le média vit : `asset` (surface asset), `workflow` (surface workflow), `tool` (médias d'outils), `capcut` (médias du projet CapCut lié).

### 4.3 Traitements média (`MEDIA_TREATMENTS`, L126-143)

16 traitements, ordonnables en pipeline (`treatments` du média) :

| Famille | Traitements |
|---|---|
| Montage / dérivation | Amélioration du montage · Compilation · Réutilisation / adaptation · Génération dérivée |
| Narration / texte | Adaptation narrative · Texte immersif · Listicle · Cartes de citations · Réaction · Mashup |
| Visuel | Template réutilisable · Boucle satisfaisante · Avant / après |
| Audio | Ajout de voix off · Voix IA · Autre |

## 5. Catégories de templates de motion (HyperFrames)

Source : `MOTION_TEMPLATE_CATEGORIES` (`app/domain/motion-template-catalog.ts`, L267-283). Formats : 9:16 et 16:9 (`MOTION_TEMPLATE_FORMATS`, L8). 15 catégories :

1. Hooks & récit — accroches, progression, révélation finale
2. Produit & UGC — présentation, unboxing, bénéfice, preuve produit
3. Service & commerce — offres locales, métier, lieu, appel à l'action
4. Tutoriel & démonstration — étapes pédagogiques, démonstrations lisibles
5. Avant / après — progression, rénovation, glow-up, résultats
6. Comparaison & données — choix, chiffres, classement, preuves visuelles
7. Témoignage & preuve — avis, cas client, portfolio, confiance
8. Voyage & découverte — récap, itinéraire, paysage, ambiance cinématique
9. Lieux & immobilier — visite, pièce, architecture, annonce
10. Cuisine & recette — ingrédients, gestes, cuisson, résultat final
11. Fitness & bien-être — routine, évolution, conseil, motivation
12. Lifestyle & annonce — événement, lancement, communauté, signature
13. Chaîne multi-outils — production coordonnant plusieurs outils spécialisés
14. Audio & cartes animées — narration ou son fourni, texte en cartes centrées, fond image ou vidéo assemblé automatiquement
15. Effets automatisés — mécaniques visuelles originales, paramètres, production en série

## 6. Compositions HyperFrames (cas d'usage concrets)

Formats animés produits par le pipeline HyperFrames, avec données, markup, styles et animation séparés :

1. Quiz du Studio de montage — `native/track-content-desktop/resources/ui-v2/src/lib/scene-engine/quizAndPatterns.ts`
2. Mocap Stickman — `app/domain/mocap-stickman-hyperframes/`
3. Démonstration Stickman — `app/domain/stickman-demo-hyperframes/`
4. Texte dynamique — `app/domain/dynamic-text-hyperframes/`
5. Illustrations en surimpression — `app/domain/overlay-illustrations-hyperframes/`
6. Formation Codex 60 s — `app/domain/codex-training-hyperframes/`
7. Templates Motion — `app/domain/motion-hyperframes/`
8. Séquences Motion — `app/domain/motion-sequence-hyperframes/`
9. Vectorization Test et Vectorize — `app/domain/vectorization-hyperframes/`

## Synthèse

Un projet Studio = **Type éditorial** (§1) × **Format** (§2) × **Niche** (§3).
Chaque média du projet = **Origine** (segments + résumé) × **Surface** × **Pipeline de traitements** (§4).
Les rendus automatiques HyperFrames suivent leur propre catalogue de **catégories × layouts** (§5) ; les compositions HyperFrames (§6) sont les formats animés correspondants.
Le montage final reste exclusivement dans CapCut, lié 1:1 au projet Studio (`projectId` ↔ `draftId`, titres exactement identiques).

## 7. Classification opérationnelle avant production

Les sections 1 à 6 décrivent les catégories et mécanismes déjà présents dans le dépôt. Cette section définit la logique de travail de `project/` : elle sert à classifier un nouveau contenu, choisir son profil de production et guider l'agent avant tout travail de média ou de montage. Les dimensions ci-dessous ne doivent pas être fusionnées dans une seule étiquette.

### 7.1 Axes à classifier

| Axe | Question à résoudre | Exemples |
|---|---|---|
| **Type éditorial principal** | Qu'est-ce que le public vient voir, apprendre ou comprendre ? | tutoriel logiciel, présentation d'un lieu, explication de chiffres, classement, récit fictif |
| **Approche de production** | D'où vient le contenu et comment sera-t-il construit ? | retravailler un contenu, assembler plusieurs sources, adapter une histoire, dériver d'une référence, créer, combiner du réutilisé et du créé pour ce projet |
| **Forme narrative** | Comment l'information ou l'histoire est-elle racontée ? | présentateur, voix off sans présentateur, démonstration écran, interview, cartes texte, forme hybride |
| **Approche visuelle et de montage** | Quels éléments visuels et quelles opérations de montage servent le mieux l'objectif ? | capture réelle annotée, titres/formes/schémas CapCut, images originales avec mouvement, clips image-vers-vidéo ciblés, combinaison de ces moyens |
| **Contraintes** | Dans quelles conditions faut-il livrer ? | format, durée, canal, ressources disponibles et état du projet CapCut |

Les propositions de la liste initiale se répartissent donc entre ces axes : « tutoriel logiciel », « présentation d'un produit ou d'un lieu réel », « récit fictif ou conceptuel » et « explication de chiffres ou classement » décrivent d'abord l'intention éditoriale; « retravailler », « assembler », « adapter », « créer avec l'IA », « combiner » et « dériver d'une référence » décrivent l'approche de production; « narration sans présentateur » décrit une forme narrative.

### 7.2 Familles éditoriales de travail

Pour guider le choix d'un profil, partir de la famille qui décrit le mieux la promesse au public. La liste est extensible, mais une famille nouvelle doit correspondre à une logique éditoriale distincte, pas à une technique de fabrication.

1. **Tutoriel / formation** — apprendre à réaliser une tâche ou suivre des étapes.
2. **Démonstration / présentation** — voir un produit, un lieu, un service ou un fonctionnement réel.
3. **Explication / décryptage / classement** — comprendre une idée, des chiffres, des faits ou un ordre de préférence.
4. **Test / comparaison** — comparer des options selon des critères visibles ou explicités.
5. **Transformation / avant-après** — comprendre ou observer un changement entre plusieurs états.
6. **Récit documentaire** — suivre une histoire présentée comme factuelle.
7. **Récit fictif / conceptuel** — suivre une histoire inventée, spéculative ou mise en scène.
8. **Réaction documentée** — répondre à un contenu ou une affirmation en apportant une démonstration ou un contexte.

Correspondance avec l'état actuel du code : Tutoriel → « Tutoriel »; Démonstration / présentation → « Démonstration »; Transformation → « Transformation avant / après »; Test / comparaison → « Test comparatif »; Récit documentaire → « Récit documentaire »; Réaction documentée → « Réaction documentée ». Les familles **Explication / décryptage / classement** et **Récit fictif / conceptuel** ne sont pas des valeurs canoniques fixes dans l'application décrite au §1. Tant que leur enregistrement exact n'est pas pris en charge, les conserver dans la classification opérationnelle de `plan.md` sans inventer ni écrire une autre valeur Studio.

#### Règle de décision automatique

Classer d'abord selon la promesse principale faite au public, pas selon l'outil, le format ou la provenance des médias. Poser cette question : **à la fin, qu'est-ce que la personne doit surtout savoir, savoir faire, découvrir ou voir changer ?**

| Indice dominant dans le brief | Famille à proposer |
|---|---|
| Apprendre à effectuer une tâche ou suivre une procédure | Tutoriel / formation |
| Découvrir le fonctionnement, les qualités ou les détails d'un objet, d'un service ou d'un lieu | Démonstration / présentation |
| Comprendre un mécanisme, un fait, des chiffres ou un phénomène | Explication / décryptage / classement |
| Choisir entre plusieurs options selon des critères | Test / comparaison |
| Voir une évolution entre un état initial et un résultat | Transformation / avant-après |
| Suivre une suite d'événements factuels | Récit documentaire |
| Suivre une histoire inventée ou un concept mis en scène | Récit fictif / conceptuel |
| Examiner ou commenter un contenu ou une affirmation | Réaction documentée |

Un titre ou un média isolé ne suffit pas à confirmer un type. Utiliser d'abord l'intention exprimée par l'utilisateur, puis les faits observés dans les sources fournies et les documents du projet. Si plusieurs familles restent plausibles mais conduisent au même profil, choisir la meilleure proposition et la marquer comme telle. Si elles changent la structure ou les ressources nécessaires, demander une seule précision ciblée. Toujours garder l'approche de production, la narration et le montage dans leurs axes distincts.

### 7.3 Du type au profil de production

Le type éditorial seul ne choisit pas le montage. Le profil est déterminé par la combinaison du type, de l'approche de production, de la forme narrative, des sources disponibles et des contraintes. Il traduit cette combinaison en décisions réutilisables :

- ressources à inspecter, capturer, préparer ou créer;
- structure narrative et rôle de chaque scène;
- éléments à fabriquer ou à annoter dans CapCut;
- automatisations existantes qui peuvent être utilisées sans contourner leurs contrats;
- contrôles à effectuer avant de considérer le montage comme prêt.

#### Profils de départ par famille éditoriale

Ces profils sont des points de départ : l'agent les adapte aux sources, à la demande et aux décisions confirmées du projet.

| Famille | Structure de départ | Ressources à privilégier | Logique de montage et contrôle |
|---|---|---|---|
| Tutoriel / formation | Résultat attendu → étapes dans l'ordre → récapitulatif | Capture réelle de l'application, narration ou textes d'étapes | Garder l'écran lisible; synchroniser zooms et annotations avec l'action; vérifier que chaque étape montrée mène au résultat annoncé. |
| Démonstration / présentation | Accroche → vue d'ensemble → détails utiles → conclusion | Images ou captures réelles du produit, du lieu ou du fonctionnement | Organiser les plans du général au détail; annoter seulement les éléments utiles; vérifier que les vues appuient la présentation. |
| Explication / décryptage / classement | Question → explication ou critères → chiffres/éléments → conclusion | Données et notes de source, schémas, cartes de chiffres, exemples | Faire apparaître un élément à la fois; garder échelles, unités et libellés cohérents; vérifier la concordance entre le récit et chaque visuel. |
| Test / comparaison | Critères → option A → option B → comparaison → résultat | Ressources comparables pour chaque option et critères explicites | Répéter le même ordre et la même présentation; mettre les différences en évidence; contrôler que la conclusion découle des éléments montrés. |
| Transformation / avant-après | État initial → étapes observables → état final | Médias des étapes avant, pendant et après | Préserver l'ordre temporel et la continuité; rendre la comparaison avant/après lisible; distinguer une étape absente d'une étape réellement observée. |
| Récit documentaire | Contexte → événements → tournant → conséquences | Éléments factuels du projet, chronologie, visuels explicatifs | Faire suivre les images par la narration; garder les faits et les interprétations distincts; vérifier que chaque scène sert la progression. |
| Récit fictif / conceptuel | Situation → intention → obstacle → changement → résolution | Scènes et éléments visuels conçus pour le récit | Maintenir personnages, objets, décor et continuité d'une scène à l'autre; rythmer le montage selon les étapes de l'histoire. |
| Réaction documentée | Contenu ou affirmation → contexte → réponse → éléments d'appui → conclusion | Extrait ou référence utile, narration de réaction, démonstration ou cartes explicatives | Distinguer visuellement la référence du commentaire; placer chaque élément d'appui au moment où il est expliqué; contrôler que le contexte reste compréhensible. |

#### Profils de départ par approche de production

L'approche de production modifie le profil éditorial; elle ne le remplace pas. Plusieurs approches peuvent être combinées dans un même projet.

| Approche | Préparation nécessaire | Conséquence sur le montage |
|---|---|---|
| Retravailler un contenu existant | Inventorier ses parties, les informations utiles et les passages à conserver ou restructurer. | Construire une nouvelle progression à partir des éléments retenus; identifier l'origine de chaque segment. |
| Assembler plusieurs contenus | Inventorier les sources et attribuer à chacune un rôle dans la séquence. | Organiser les éléments selon la narration; harmoniser leur rythme et leur présentation sans confondre les sources. |
| Adapter une histoire | Définir ce qui doit rester identique dans l'idée et ce qui change dans le contexte, les scènes ou la narration. | Traduire chaque étape de l'histoire en scènes cohérentes; contrôler les raccords et la continuité. |
| Dériver d'une référence | Décrire les caractéristiques utiles de la référence — sujet, rythme, structure ou point de vue — et les objectifs du nouveau contenu. | Construire une réalisation propre au projet à partir de ces caractéristiques; éviter d'importer la référence comme si elle était une ressource du projet. |
| Créer avec l'IA | Repérer les médias manquants et décider où une génération apporte une valeur claire; préparer des références et contraintes de continuité. | Ajouter uniquement les médias nécessaires au profil; le montage final et son contrôle restent dans CapCut. |
| Créer sans génération IA | Définir les scènes à partir du brief et inventorier les moyens disponibles pour les produire. | Favoriser les captures, éléments originaux, formes, titres et animations réalisables avec les ressources du projet. |
| Combiner réutilisé et créé pour le projet | Classer les médias par segment selon leur origine et préciser le rôle des éléments nouveaux. | Faire cohabiter les sources et les ajouts sans perdre leur rôle dans la narration; appliquer le résumé d'origine calculé décrit au §4. |

Par défaut, ne pas choisir la génération vidéo intégrale. Pour une formation logicielle, commencer par la démonstration réelle si une capture source est disponible, puis ajouter des annotations CapCut et des schémas simples. Pour les autres sujets, choisir l'approche hybride qui répond aux besoins constatés dans le dossier.

### 7.4 Fiche à enregistrer dans `plan.md`

La première action de fond sur une nouvelle demande vidéo est la classification initiale, même si elle est provisoire. Après recherche, vérification des sources et création ou reprise du dossier, inscrire sa version de production au début de `plan.md`, avant tout travail sur les médias ou la timeline :

```markdown
## Classification et profil de production

- Statut : Confirmée | Proposition | À arbitrer
- Type éditorial principal : …
- Approche de production : …
- Forme narrative : …
- Approche visuelle et montage recommandée : …
- Profil de production : …
- Faits et indices observés : …
- Ressources disponibles / manquantes : …
- Décisions qui bloquent : Aucune | …
```

Une valeur inconnue reste « À préciser ». La classification automatique peut être une proposition ou être confirmée par des éléments observables; l'agent ne doit pas inventer une certitude ni interrompre le travail pour une préférence qui ne change pas le plan. Si deux interprétations plausibles conduisent à des montages sensiblement différents, poser une question ciblée avant de produire les médias.

### 7.5 Amélioration durable

Après une correction ou une production terminée, l'agent compare la classification proposée aux corrections de l'utilisateur et aux faits constatés. Quand le résultat apprend une règle réutilisable, ajouter un cas concis à cette référence avec le signal du brief, la classification retenue, la raison et l'effet sur le profil. Les corrections confirmées deviennent des exemples réutilisables; une hypothèse ou un cas ambigu reste explicitement marqué comme tel. L'amélioration entre projets repose sur ces règles et exemples conservés dans `project/`, pas sur une mémoire implicite du modèle. Toute future intégration dans l'application devra reprendre cette classification comme contrat au lieu d'inventer un second vocabulaire.

Format d'un exemple réutilisable :

```markdown
- Signal du brief : …
  - Classification initiale : …
  - Classification retenue et statut : …
  - Indice décisif / correction confirmée : …
  - Effet sur le profil de production : …
```

Ne pas recopier une remarque privée de `users.md` mot pour mot dans le référentiel. Conserver uniquement la règle générale utile; les détails propres au projet restent dans son dossier.
