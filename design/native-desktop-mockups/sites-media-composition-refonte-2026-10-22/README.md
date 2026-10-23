# Sites et médias — comparaison des deux états du panneau — 22 octobre 2026

## Preuve native : avant et après

Ces captures viennent du binaire natif reconstruit. Chaque paire garde le même viewport et compare l’écran avant la modification au résultat actuel.

| Panneau affiché | Avant | Après — binaire natif |
|---|---|---|
| `1280 × 820` | ![Avant, panneau affiché](before-shown-1280x820.png) | ![Après natif, panneau affiché](after-live-shown-1280x820.png) |

| Panneau masqué | Avant | Après — binaire natif |
|---|---|---|
| `1280 × 820` | ![Avant, panneau masqué](before-hidden-1280x820.png) | ![Après natif, panneau masqué](after-live-hidden-1280x820.png) |

Les deux états ont aussi été capturés à la taille minimale `980 × 680` : [panneau affiché](after-live-shown-980x680.png) · [panneau masqué](after-live-hidden-980x680.png). Le dossier contient les empreintes et le relevé d’audit dans [la preuve complète](preuve-native-2026-10-23.md).

## Maquettes V2 — référence visuelle

La planche ci-dessous est la proposition HTML/CSS qui a servi de référence avant les captures du binaire natif. Elle n’est pas la preuve du build final.

![Comparaison des quatre vues de la proposition : avant/après, panneau affiché/masqué](comparison-quatre-etats-2560x1724.png)

- **Proposition avec panneau affiché :** [HTML/CSS](after-proposal-v2.html) · [PNG](after-proposal-v2-1280x820.png).
- **Proposition avec panneau masqué :** [HTML/CSS](after-proposal-v2-panel-hidden.html) · [PNG](after-panel-hidden-1280x820.png).
- [Planche statique avant/après avec panneau affiché](comparison-avant-apres-2560x862.png).

## Détail de la proposition V2

### Panneau affiché

- **Avant :** la capture live réserve environ `420 px` à Sites (`x≈76–496`) et `784 px` au panneau droit. Les cartes Recherche, Favoris et Tâches sont empilées.
- **Après :** Sites reçoit `814 px` (`x=76–890`), le dock `390 px` (`x=890–1280`). La recherche devient un bandeau horizontal; Favoris et Tâches sont placés côte à côte dessous.

### Panneau masqué

- **Avant :** la capture live montre Sites sur toute la largeur (`≈1204 px`). Le build actuel passe alors à deux colonnes : Recherche et Favoris dans la colonne gauche, Tâches à droite.
- **Après :** la zone reste pleine largeur; la recherche prend la première rangée, Favoris et Tâches la seconde. La colonne Tâches gagne l’espace rendu par le dock masqué.

## Géométrie et changements livrés

| Élément | Avant — panneau affiché | Après — panneau affiché | Avant — panneau masqué | Après — panneau masqué |
|---|---|---|---|---|
| Zone Sites | `≈420 px` | `814 px` | `≈1204 px` | `≈1204 px` |
| Dock droit | `≈784 px` | `390 px` | masqué | masqué |
| Recherche | Carte empilée | Bandeau pleine largeur, 3 zones horizontales | Colonne gauche au-dessus des favoris | Bandeau pleine largeur au-dessus des deux colonnes |
| Favoris / Tâches | Empilés sous la recherche | Côte à côte; Favoris `38 %`, plafonné à `360 points` | Favoris à gauche; tâches à droite | Favoris `38 %`, plafonné à `360 points`; tâches prennent l’espace restant |
| Données | État live; bas de la liste hors viewport | Fournisseur, favoris, tâches et résultats observés conservés | Trois tâches et résultats visibles dans cette capture | Même contenu réorganisé dans l’espace complet |

Dans le bandeau Recherche après, le titre/description, le fournisseur **Meta AI** et le message de connexion sont alignés en trois zones. Les boutons **Ajouter une URL** et **Gérer les favoris**, les cinq favoris à reprendre, ainsi que les trois tâches observées et leurs états sont conservés. Aucun changement de comportement des actions n’est représenté.

## Origine et limites des images

Les captures **avant** viennent de `agent-control.mjs snapshot`, scope `egui_framebuffer`, sur le build `target/debug/track-content-desktop.exe` (SHA-256 `419f6d15bdae5481d223105e3118a4574eea1f235a364f432c8f1882411ea854`). La capture panneau affiché a SHA-256 `3602e4ac89d831e0f018ea7301dc754f8f1fe94c3ca914bafc8a3b97cf85b7d7`; la capture panneau masqué a SHA-256 `9434d2e9066a741fd3db9526015f649dd7a41d0e6e291fd6107f3de3424e1875`. Elles viennent de la même session et du projet **Une minute pour commencer**.

Les captures **après** viennent du bundle natif `2bb00a1a77ec82c7a3a2fa31ce523c7613e0003f1d5dd81022d44e707cae4`, publié le 23 octobre 2026. Elles utilisent le même projet et la même session. Le snapshot egui n’inclut pas les pixels CEF; il montre fidèlement le shell, la disposition Sites et la largeur allouée au panneau, sans montrer les pages restaurées du navigateur.

## Première exploration rejetée

La première proposition est conservée dans [`after-proposal-1280x820.png`](after-proposal-1280x820.png) et [`after-proposal.html`](after-proposal.html) pour l’historique. Elle ressemblait trop à l’écran courant; elle n’est **pas** la proposition présentée ici.

## Statut de réalisation

La disposition V2 est implémentée, compilée et capturée dans le binaire natif. La preuve comprend les deux états du panneau à `1280 × 820`, plus les vues responsive à `980 × 680`. La largeur par défaut de `390 points egui` est mémorisée uniquement pour Sites; la largeur partagée des autres écrans reste séparée. À partir de `700 points egui`, Recherche passe sur une rangée et Favoris/Tâches se partagent la suivante; sous ce seuil, les trois cartes s’empilent. Voir la [spécification détaillée](implementation-spec.md) et la [preuve native complète](preuve-native-2026-10-23.md).
