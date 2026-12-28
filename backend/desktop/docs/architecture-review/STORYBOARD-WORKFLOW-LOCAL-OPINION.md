# Avis local — Le storyboard dans la création vidéo pilotée par agents

- **Date :** 2026-12-28. **Base lue :** `main` @ `4093263e`, arbre propre au début de la lecture.
- **Méthode :** lecture seule. Aucun build, test, lancement du logiciel ni capture (une capture crée des fichiers). Ce fichier est le seul créé dans le dépôt. Le dossier ne contenait aucun autre avis sur ce sujet.
- **Marques :** `[lu]` lu dans le code ; `[déduit]` conséquence du code, à confirmer par un essai ; `[rapport]` repris d'un compte rendu du dépôt, non revérifié.
- **Chemins :** `editing_studio/`, `niche_forge/`, `active_planner/`, `agent_cli/`, `ui_bridge/` sont sous `backend/desktop/src/` ; `docs/` sous `backend/desktop/` ; `ui/` désigne `frontend/desktop-ui/src/`. `03`, `07` et `13` sont les consignes de `memory/agents/`.
- **Vocabulaire :** *beat* = un court morceau de la voix ; *plan* = ce qui reste à l'écran, sur un ou plusieurs beats ; *storyboard* = le découpage de toute la vidéo plan par plan ; *planche* = l'objet actuel du Studio (12 images clés par scène).

## 0. Verdict

**Oui, le storyboard compte. C'est, à mon avis, la relecture humaine la plus rentable qui manque.** Sa place : après la voix et le découpage en beats, avant toute recherche ou génération de médias.

**Mais n'ajoutons pas un nouvel objet.** Le document `script-visuals` contient déjà l'essentiel d'un storyboard. Il manque de quoi le **voir d'un coup d'œil**, **réagir** dessus, et **suspendre la production** tant qu'il n'est pas relu, quand vous le demandez.

**Un préalable :** dans la planche actuelle, une seule remarque « Corriger » ou « Refaire » empêche définitivement la validation (§ 2.3). Une nouvelle interface bâtie sur cette boucle reproduirait le défaut.

## 1. Importance, moment et forme

### 1.1 Pourquoi

1. **Ce qui coûte vient après** : recherche et licences, images générées sous quota gratuit, motion design, montage. Changer d'idée sur une ligne de texte coûte peu ; sur 87 visuels montés, beaucoup.
2. **Dans le planificateur, le premier arrêt humain sur les visuels arrive tard.** Le gabarit de 19 étapes n'a aucune porte entre « liste de plans » (09) et « premier montage » (12) ; la revue des segments est à l'étape 16 `[lu : niche_forge/compiler.rs:26-160]`. Visuels exige bien un placement approuvé avant transfert, mais un agent peut l'approuver lui-même (§ 2.3).
3. **C'est déjà arrivé.** Sur EP01 ASML (15 décembre), les 87 « visuels » montés étaient des cartes de travail : en-têtes techniques, minutages, phrase du script au centre. Découvert à l'étape 16, tout a été refait `[rapport : docs/niche-bootstrap/EP01-ASML-REAL-VISUALS-RETOUCH-SPEC.md §0]`. Les étapes 09 et 10 étaient passées avec le seul contrôle `non_empty_artifact` `[rapport : EP01-ASML-VISUALS-PHASE-REPORT.md]`. Aujourd'hui, le compilateur n'ajoute toujours aucun contrôle de contenu à ces deux étapes ; seul un skill de niche peut en déclarer `[lu : style_checks]`.

Le compte rendu les appelle lui-même « cartes storyboard/debug » : elles portaient ce qu'on attend d'un storyboard. À mon avis, avec un écran fait pour le lire, il n'aurait pas eu à devenir des images `[déduit]`.

Vos règles demandent d'ailleurs déjà ce storyboard : `03` exige progression, porteur d'attention, son, mouvement et raccord de chaque plan, sur toute la durée. Il se fait aujourd'hui dans des fichiers libres que le panneau Dossier n'affiche pas : `project/00000017/docs/` contient une liste de 87 plans couvrant 174 beats.

### 1.2 À quel moment

```
Script audité
  → voix validée + SRT               pipeline radio-cut
  → découpage en beats               pipeline auto-beats
  ★ PORTE A : storyboard d'intention   direction, rythme, matière ; aucune dépense de quota
  → recherche et production des médias
  ★ PORTE B : storyboard illustré      seulement ce qui s'écarte de A
  → transfert au montage, animation, son
  → pilote acte 1 → porte finale → export
```

- **Après la voix** : `13` impose la voix complète avant toute recherche visuelle et interdit de deviner les durées. Avant la voix, un plan des actes suffit.
- **À la porte A**, quelques **images témoins** (l'accroche et une par acte) pour valider la direction artistique, pas une image générée par plan.
- **Proportion** : vidéo de 90 s ou moins, A et B fusionnées ; format long, acte par acte, comme le pilote ; quiz et gabarits, pas de storyboard, le gabarit en tient lieu.
- **Autonomie** : en « Tout auto », le storyboard est produit, marqué « non relu », et ne bloque pas.

### 1.3 Sous quelle forme

Une fiche par **plan à l'écran**, pas un texte libre. Un plan peut réunir plusieurs beats (EP01 : 87 plans pour 174 beats).

| Contenu de la fiche | État actuel |
|---|---|
| Mots de la voix, début, fin | existe |
| Intention, rôle, matière, consigne visuelle | existe par beat, **jamais affiché** |
| Médias candidats, recommandation, licence | existe |
| Foyer d'attention, texte à l'écran, mouvement, raccord, son | à ajouter |
| Détail par seconde (plans animés seulement) | à ajouter, replié ; même forme que `timingCues` de `visual-shot-list.v1` |
| Vu, à revoir ou validé, et par qui | à ajouter |

Les 12 images clés restent utiles pour un plan image-vers-vidéo, comme détail de ce plan.

## 2. Ce qui existe, ce qui manque

### 2.1 Le même découpage a déjà cinq représentations

| Représentation | Où | Rôle réel |
|---|---|---|
| Document `script-visuals` | `editing_studio/script_visuals*.rs`, écran **Visuels** | La plus complète pour un storyboard. Le code la nomme déjà « unique SSOT » (`editing_studio/ai_video_pool/planner.rs:290`). |
| Planche de conception | `editing_studio/design.rs`, écran **Frame & Design** | 12 images par scène, versions, remarques ancrées, validation. Suppose les images déjà produites. |
| `visual-shot-list.v1` | `backend/desktop/schemas/`, étape 09 | Export du document précédent **ou** fichier écrit à la main ; les contrôles lisent le fichier. |
| `production_plan_v2` | `backend/desktop/src/agent_contract.rs`, recettes d'agents | La recette `software-tutorial` a une tâche « Préparer le storyboard » qui le produit ; circuit séparé. |
| `storyboard.md`, `shot-list.md` | `project/<id>/` | Pratique réelle, absente du panneau Dossier. |

Le mot « storyboard » est en outre déjà à l'écran dans **Motion Templates**, pour une liste d'emplacements d'images : c'est autre chose.

### 2.2 Déjà solide, à réutiliser `[lu]`

- Beats calés sur la voix (`auto-beats`), candidats avec provenance et licence.
- Un placement « proposé » ne peut pas être transféré au montage (`editing_studio/script_visuals_transfer.rs:788`).
- Contrôles de couverture, d'image fixe, de diversité et de boucles (`script_visuals_check.rs`).
- Une boucle de correction complète dans la **revue vidéo** : résoudre, rouvrir, retirer (`editing_studio/store.rs`). Et la retouche ciblée d'un élément de l'aperçu (`targeted_edits.rs`).
- Dans la planche : remarques ancrées, réservations avec bail, événements avec attente.
- Des contrôles de la liste de plans (diversité des formats, coût nul) dans le vérificateur du planificateur, actifs si un skill de niche les déclare (`active_planner/verifier/quality.rs:133` et `:240`).
- Cartes de décision qui désignent l'écran, la vue et le minutage ; politique de revue ; décisions de l'utilisateur protégées dans `desktop rpc` (`agent_cli/desktop_rpc.rs:120`).
- Le « recap » rend une composition temporaire sans l'enregistrer : précédent direct pour une animatique.

### 2.3 Défauts actuels de la revue, à corriger quel que soit votre choix

1. **Cul-de-sac.** `accept_correction` et `request_rework` n'existent que dans les tests (`editing_studio/design.rs:1455` et `:1502`, `#[cfg(test)]`). `resolve_comment` n'accepte que les simples remarques (`:1435`). `approve_board` refuse toute correction ouverte ou « À vérifier » (`:1636`). Aucune remarque ne se supprime, et le compte se fait par projet : refaire le découpage n'y change rien. **Une seule correction demandée bloque donc la planche du projet, et avec elle la synchronisation live vers le montage** `[lu]`. Les appelants ont disparu le 10 décembre avec le module de l'ancienne interface (commit `6280e730`). Le test d'aller-retour ne peut pas le voir : il appelle ces fonctions réservées aux tests (`:2736`, `:2765`).
2. **Boutons muets.** « Valider la planche » et « Résoudre » ne traitent pas l'erreur (`ui/lib/frameReviewStore.svelte.ts:415-427`). Le motif de blocage, calculé par Rust, n'est jamais affiché. « Rouvrir » appelle la même fonction, qui ignore la demande `[déduit : le clic ne produit rien de visible]`.
3. **Intentions invisibles.** La planche n'affiche ni `intent`, ni `visual_rationale`, ni `motion_plan`. L'onglet « Script & Passages » de Visuels ne montre que l'acte, les bornes et le texte.
4. **Repères mal placés et invisibles.** Les coordonnées sont mesurées sur le cadre d'aperçu et non sur l'image, le zoom est ignoré, et aucun repère n'est dessiné (`ui/components/studio/frame-review/StudioFrameReviewView.svelte:145-178`, `:297-348`) `[déduit pour le décalage]`.
5. **Vignettes recadrées en 16:9** (même fichier, `:766`) : d'une image verticale, on ne voit qu'une bande `[déduit]`.
6. **La validation n'est pas réservée à l'humain.** `script-visuals edit` et `studio.visuals.apply` (sans porte) acceptent `approved`, et le placement n'enregistre pas qui l'a décidé. La synchronisation planche → montage exige la validation en commande live, mais pas par `editing-studio design sync-composition` `[lu]`.
7. **Deux règles se heurtent** : `07` impose 12 images par scène de planche ; `03` réserve la densité de 12 aux clips image-vers-vidéo.

### 2.4 Ce qui manque vraiment

- Une vue d'ensemble de tous les plans.
- Des remarques à la bonne échelle (plan, acte, vidéo), pas seulement sur une image.
- Une boucle complète : demander, corriger, comparer, accepter ou reprendre.
- Une validation humaine identifiable, qui ne tombe que pour les plans modifiés.
- Un état « carte de travail » et un contrôle qui l'arrête avant livraison.
- Une porte dans le planificateur, et une animatique avant production.

Le calage sur la voix, la gestion des droits, les réservations et les événements existent déjà.

## 3. Comment je l'organiserais

### 3.1 Une seule vérité, des vues

```
ScriptVisualDocument   (beats, plans, consignes, médias : la vérité)
   ├─ écran Storyboard
   ├─ animatique         (rendu temporaire, montage non modifié)
   ├─ revue              (remarques, verdicts, réservations, événements)
   ├─ contrôles
   └─ export shot-list.v1.json
```

Les fichiers libres et les recettes s'importent dans ce document ou sont abandonnés.

### 3.2 Données

- Une liste facultative de **plans** dans le document : les beats réunis, puis `focus`, `on_screen_text`, `motion`, `transition_out`, `sound_cue`, `timing_cues`. Un placement sait déjà couvrir plusieurs beats (`passage_ids`), mais il suppose un média : il faut pouvoir regrouper avant. Sans cette liste, un beat vaut un plan, et les anciens documents restent lisibles.
- Deux tables, créées par migration et écrites par Rust : remarques (avec leur **portée**) et verdicts (empreinte du plan, auteur).
- États repris de la revue vidéo : à corriger → en cours → à vérifier → résolue, avec rouvrir et retirer.
- La validation est **calculée** : un plan est validé si le dernier verdict humain est favorable et si son empreinte (texte, consigne, intention, matière, SHA du média) n'a pas changé. Modifier un plan ne fait retomber que celui-là. Aujourd'hui, toute nouvelle image annule la validation de toute la planche (`design.rs:1005`).
- **Le logiciel dessine lui-même la carte d'un plan sans média** : texte, consigne, matière. L'agent n'a plus d'image de storyboard à fabriquer. S'il produit tout de même une image provisoire, le candidat porte un drapeau « carte de travail ».

### 3.3 Flux agent

Les trois premières commandes existent ; les commandes `storyboard` sont des propositions.

```
pipeline radio-cut
pipeline auto-beats
script-visuals edit                      champs à étendre
storyboard check <projet> [--act <id>]
storyboard present <projet> [--act <id>]         carte de décision + événement
storyboard events <projet> --after <n> --wait-ms 30000
storyboard claim-next  /  storyboard submit      passe « à vérifier », avec explication
storyboard require-approved <projet> --act <id>  avant de produire
```

L'agent ne valide jamais à votre place ; son auto-contrôle est enregistré comme tel. La validation est un clic à l'écran, ou `desktop rpc` avec vos mots exacts, comme pour la planche aujourd'hui. L'agent peut marquer un plan « j'hésite » : il vous est montré en premier.

### 3.4 Vérifications

| Contrôle | Effet |
|---|---|
| Toute la voix couverte par les beats, sans trou ni chevauchement | bloque la porte A |
| Intention, consigne, foyer et matière renseignés | bloque A |
| Formats répétés, part Google Flow (règles existantes) | bloque A |
| Durée de plan hors de la fourchette du style | avertit |
| Consignes identiques ou passe-partout | avertit |
| Média sans provenance ou licence | bloque le transfert |
| Carte de travail au montage ou à la livraison | bloque |
| Plans de l'acte non validés par l'humain | bloque si la politique de revue le demande |
| Écart entre montage et storyboard validé | avertit à la porte finale : vos retouches sont légitimes |

**Limite :** aucun de ces contrôles ne juge si un plan est bon. Un contrôle vert ne doit jamais s'afficher « validé ».

### 3.5 Planificateur

Pas de 20ᵉ étape : `STEP_SEEDS` est un tableau de 19 dont dépendent gabarits et tests. Je donnerais à l'étape 09 une décision `review_segment`, avec sa propre règle dans `apply_review_policy_to_steps` (`active_planner/review_policy.rs:88`, qui traite aujourd'hui quatre étapes nommées) : bloquante en revue régulière, non bloquante en « Tout auto ». L'étape 16 reste : la 09 juge l'intention, la 16 le résultat. Les plans de projet déjà compilés garderaient leurs anciennes étapes `[déduit]`.

## 4. La présentation que je recommande

Le principe : **tout voir d'abord, juger ensuite, et passer de l'ensemble au détail sans changer d'écran.**

### 4.1 Une seule page, trois distances

Comme sur une carte : on s'approche d'un clic, on recule avec Échap, sans perdre sa place. Les exemples ci-dessous ont des valeurs fictives.

**Distance 1, le film.** C'est l'écran d'ouverture.

```
VIDÉO EXEMPLE · 8 min · 90 plans                         [▶ Animatique] [Filtrer]
À regarder d'abord : 5 « j'hésite » · 3 sans licence · 1 répétition
─────────────────────────────────────────────────────────────────────────────────
Rythme    ▓▓▒▒▓░░▓▒▒▓ │ ▒▒▒▓▓░░▒▒▓▓▓ │ ░▓▓▒▒▓░▒▓▓▒ │ ▓▒▒░▓▓▒▓
              ●             ▲    ▲                ●
─────────────────────────────────────────────────────────────────────────────────
ACTE 1 · L'accroche · 22 plans                                   [Valider l'acte]
[img ✓][img ✓][img  ][img ✎][txt !][img  ][img  ][img  ][img  ][img  ] …
ACTE 2 · La machine · 26 plans                                   [Valider l'acte]
[img  ][img  ][img  ][img  ][img  ][img  ][img  ][img  ][img  ][img  ] …

▓ vidéo   ▒ schéma animé   ░ image        ● votre remarque   ▲ problème détecté
```

Le ruban montre le rythme et la monotonie, le mur de vignettes les répétitions. Une liste de textes ne montre ni l'un ni l'autre.

**Distance 2, un acte.** Cartes plus grandes : image au vrai format, minutage, début de la narration, matière, statut. Maj+clic pour réunir plusieurs plans.

**Distance 3, un plan.** À l'écran : grand aperçu à gauche, fiche à droite.

```
‹ Acte 2    Plan 31 / 90 · 2:38 → 2:44 · 6,0 s · 2 beats    ‹ ›   ▶ écouter ce plan
─────────────────────────────────────────────────────────────────────────────────
  [ grand aperçu au vrai format ; un clic pose le repère ① ]

  Voix        « Treize nanomètres et demi… »          (mots sélectionnables)
  Intention   faire sentir l'échelle
  Regarder    la longueur d'onde
  Matière     schéma animé
  Mouvement   la règle se resserre
  Raccord     le trait devient le miroir
  Son         clic sec sur « demi »
  Variantes   [A recommandée] [B] [C]                     Source et licence ▸
─────────────────────────────────────────────────────────────────────────────────
  Porte sur : (•) ce plan  ( ) ce repère  ( ) ces mots  ( ) l'acte  ( ) tout
  [ Écrire…                                        ]     [Corriger]     [✓ Bon]
```

### 4.2 Réagir à l'ensemble ou à un détail

Ce qui fait le confort : **un seul geste « remarquer », dont la portée suit ce que vous regardez et reste affichée avant l'envoi.**

| Vous voulez dire | Geste | L'agent reçoit |
|---|---|---|
| « Trop de texte à l'écran » | écrire depuis le film | une consigne pour toute la vidéo ; il rend la liste des plans modifiés |
| « L'acte 2 est monotone » | cliquer le titre de l'acte | les plans de l'acte |
| « Ces trois-là se ressemblent » | Maj+clic | trois plans |
| « Ce plan ne montre pas le sujet » | ouvrir le plan | un plan |
| « Ce coin est illisible » | tracer sur l'image | le plan et un rectangle **sur l'image** |
| « Ce mot doit apparaître » | surligner la narration | le plan, les mots, l'instant |

L'animatique complète cela : la voix défile avec les cartes et les médias ; une touche met en pause et commente le plan en cours.

### 4.3 Après les corrections

Ne pas vous redemander de tout relire. Une vue « Depuis votre dernière visite : 7 plans modifiés » montre l'avant et l'après côte à côte, avec votre remarque, puis **Accepter** ou **Reprendre**.

### 4.4 Ce qui rend l'écran reposant

- Aucune saisie obligatoire, brouillons gardés, reprise à l'endroit quitté.
- Bouton franc : « Valider l'acte 2 (26 plans, dont 18 jamais ouverts) ».
- Aucun bouton muet : un bouton indisponible dit pourquoi.
- Format réel de la vidéo ; ni identifiant ni chemin sur les cartes.
- Clavier : Espace lire, ← → changer de plan, Entrée approcher, Échap reculer, V bon, C commenter.
- Images fixes dans la grille, chargées à mesure, jamais des centaines de lecteurs vidéo.
- Un état n'est jamais indiqué par la seule couleur.

### 4.5 Où le mettre

Dans **Visuels**, à la place de l'onglet « Script & Passages », aujourd'hui une simple liste. Pas de nouvel écran. Pour éviter la confusion, je donnerais le nom « Storyboard » à cette vue et renommerais celui de Motion Templates en « Images du modèle ». On réutilise la timeline des visuels, le lecteur, le voile de réservation (`ZoneLockShield`) et les cartes de décision, qui ouvriraient directement le bon plan.

## 5. Pièges à éviter

1. **Créer un sixième format** à côté des cinq.
2. **Fabriquer des images pour « faire » le storyboard** : elles finissent sur la timeline.
3. **Se fier à un test qui passe par des fonctions que l'écran ne peut pas appeler** : tester la revue par le RPC et la CLI.
4. **Laisser un agent s'auto-valider.**
5. **Tout invalider** au moindre changement : vous cesseriez de valider.
6. **Demander des dizaines de validations une à une** : valider par acte, montrer d'abord les doutes et les problèmes.
7. **Imposer 12 images à tous les plans** : cela pousse au remplissage, que la règle interdit.
8. **Prendre un contrôle automatique pour un jugement.**
9. **Écraser vos retouches au montage** pour revenir au storyboard : signaler l'écart, ne pas l'annuler.
10. **Annoncer un gain de temps** avant de l'avoir mesuré. Mesure utile : par vidéo, le nombre de visuels refaits après montage.

## 6. Ordre de réalisation

| Lot | Contenu | Ce que vous y gagnez |
|---|---|---|
| 0 | Réparer la revue : accepter et reprendre, erreurs affichées, repères sur l'image, vignettes au bon format | La validation redevient possible |
| 1 | Storyboard en lecture seule (trois distances) sur `script-visuals`, sans changer les données | Vue d'ensemble immédiate ; on voit ce que les agents écrivent vraiment |
| 2 | Remarques à portée, états, validation humaine par acte, porte à l'étape 09 | Réagir à l'ensemble ou au détail |
| 3 | Nouveaux champs, contrôles, carte de travail | Les cartes de travail ne passent plus au montage |
| 4 | Animatique, avant/après, écart montage ↔ storyboard | Juger le rythme avant de produire |

Les lots 0 et 1 sont indépendants et utiles seuls.

## 7. Décisions qui vous reviennent

1. En « Tout auto », le storyboard doit-il bloquer ? Je recommande **non**, avec la mention « non relu ».
2. Réserver les 12 images aux clips image-vers-vidéo ? Je recommande **oui** ; cela modifie votre décision du 18 octobre.
3. Valider acte par acte ou la vidéo entière ? Je recommande **acte par acte**.

## Annexe — limites et remarques

- Les défauts d'écran viennent de la lecture du code ; je n'ai rien vu tourner.
- **Pour vérifier le défaut 1, ne pas utiliser un vrai projet** : la remarque ne peut pas être retirée. Utiliser un profil et un projet de test isolés.
- Constaté en passant : la retouche du 15 décembre a rendu des schémas et des cartes avec `msedge.exe --headless` `[rapport : EP01-ASML-REAL-VISUALS-RETOUCH-REPORT.md]`, ce que la règle `07` interdit.
