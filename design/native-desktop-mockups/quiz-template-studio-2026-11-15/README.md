# Studio Quiz — captures de référence et maquettes natives — 15 novembre 2026

Les captures baseline ont été produites depuis le build diagnostique courant, avec profil Desktop et données de montage temporaires isolés. Aucune interaction avec le montage utilisateur n’a été effectuée.

## Captures avant implémentation

- [Montage vidéo large — 1920 × 1028](./baseline-wide-isolated/editing-studio-montage-video.png)
- [Montage vidéo compact — 980 × 780](./baseline-compact-isolated/editing-studio-montage-video.png)
- Les manifestes `snapshots.json` dans chaque dossier conservent les paramètres du diagnostic.

## Captures après implémentation

Les captures initiales proviennent du binaire `gui-diagnostics` compilé après les changements Quiz. Chaque dossier inclut son manifeste; `fixtureRevisionUnchanged: true` confirme que le profil temporaire synthétique n’a pas été modifié.

- [Catalogue large — 1920 × 1028](./verified-wide/editing-studio-montage-video.png)
- [Catalogue compact — 980 × 780](./verified-compact-catalog/editing-studio-montage-video.png)
- [Inspecteur Quiz compact — 980 × 780](./verified-compact-inspector/editing-studio-montage-video.png)

La première revue confirmait l’ordre du panneau large (Quiz entre Effects et Bibliothèque), la rangée compacte à sept destinations et la sélection du clip Quiz. La capture seule ne prouvait pas le défilement de l’Inspecteur; voir la revue finale ci-dessous.

## Captures et audit visuel final

Ces captures ont été prises après la correction des largeurs des champs et des badges 9:16, avec le build `gui-diagnostics` final et des profils synthétiques isolés.

- [Catalogue et Inspecteur larges — 1920 × 1028](./final-ui-wide/editing-studio-montage-video.png)
- [Inspecteur compact — 980 × 780](./final-ui-compact/editing-studio-montage-video.png)

La revue confirme le titre « GABARITS QUIZ », les trois badges 9:16 compacts, les champs Question et Options à pleine largeur, l’ordre des destinations et le clip Quiz sélectionné dans la timeline. En 980 × 780, l’explication est coupée au bord inférieur et les réglages suivants restent hors cadre. Le code place l’Inspecteur dans une `ScrollArea`, mais aucune barre n’est visible sur les captures et aucun geste de défilement n’a été rejoué : l’accès aux champs masqués n’est donc pas prouvé ici. La zone WebView2 noire ne permet aucune conclusion sur le rendu Quiz. Une notification transitoire « Actualisation… » apparaît partiellement en bas à droite. Les manifestes indiquent `fixtureRevisionUnchanged: true`, `actionParityTested: false` et `releasePackageTested: false`.

## Cas pratique réel

- [Quiz du drapeau du Ghana — données, parcours et critères de vérification](./quiz-case-ghana.md)
- [Écran Desktop avec le cas présélectionné — 1920 × 1080](./pratique-ghana/editing-studio-montage-video.png)
- [Manifeste du profil temporaire](./pratique-ghana/snapshots.json)
- [Journal de la session native et identifiants des compositions](./pratique-ghana/README.md)

Le cas a été joué dans la fenêtre de l’application avec un profil Desktop isolé : insertion et modification d’un clip Ghana en 9:16, ajout puis déplacement d’un clip Sénégal, puis drag/drop et sauvegarde d’un clip Ghana en 16:9. Les captures live prouvent les interactions et l’état de l’inspecteur. Après correction du masque de l’indice, le parcours produit des prévisualisations Pixi réelles de 9 secondes à 30 i/s dans les deux formats : 800 × 450 en paysage et 450 × 800 en portrait. Les images à 8,5 s en paysage et à 16,5 s en portrait montrent la bonne réponse Ghana révélée. Le rapport, les requêtes, les MP4 et les captures sont dans [le dossier de preuve](./pratique-ghana/README.md). Le paysage utilise une disposition scindée, avec indice à gauche et question/réponses à droite; les tests vérifient les contrats, la géométrie et l’ordre du masque. Le runtime CEF 154.0.34 a été repris localement depuis un autre worktree puis vérifié. L’opération métier d’éclatement a aussi été exécutée et vérifiée en base sur une composition de contrôle : 16 calques liés et 88 keyframes. Le clic UI d’éclatement, le rendu pleine définition et le scrubbing restent à qualifier.

Le code de `composition_workspace_panel` rend en large les onglets Séquences, Médias, Skills, Effects, puis Bibliothèque; la capture confirme cet ordre visible. En compact, le rail rend Médias, Bibliothèque, Skills, Effects, Aperçu et Inspecteur. Le panneau gauche occupe environ 642 px de largeur en large. Le mode compact conserve une rangée de navigation de 7 boutons à 980 px après l’ajout de Quiz; la Bibliothèque reste à sa position actuelle, en deuxième.

## Maquettes du panneau Quiz

Les SVG utilisent les captures baseline comme fond et des éléments vectoriels aux couleurs du thème Studio (`#262626`, `#303030`, `#3b3b3b`, accent `#00c1cd`). Ils documentent séparément le catalogue large, le catalogue compact et l’inspecteur compact. Ce sont des maquettes déterministes de l’interface, pas des captures du logiciel après implémentation.

- [Catalogue Quiz large — PNG](./quiz-panel-wide.png) · [source SVG](./quiz-panel-wide.svg)
- [Catalogue Quiz compact — PNG](./quiz-panel-compact.png) · [source SVG](./quiz-panel-compact.svg)
- [Inspecteur Quiz compact — PNG](./quiz-inspector-compact.png) · [source SVG](./quiz-inspector-compact.svg)

### Comparaison au code mesuré

| État | Capture avant | Modification proposée | Vérification visuelle |
|---|---|---|---|
| Panneau large | 5 onglets, puis Bibliothèque; panneau gauche d’environ 642 px | Quiz suit Effects et précède Bibliothèque; les 6 onglets tiennent sur la largeur existante | La capture maquette garde la même boîte du panneau et la même densité du bandeau. |
| Navigation compacte | 6 boutons, Bibliothèque en deuxième position | Quiz suit Effects et précède Aperçu; la Bibliothèque garde sa position | Les 7 boutons tiennent à 980 px; catalogue et Inspecteur sont deux destinations compactes distinctes. |
| Catalogue | Le code actuel n’a pas de cartes de templates Quiz | Trois cartes tirées de `crate::quiz_video::TEMPLATES`; durée suggérée du domaine | Les textes restent lisibles à la taille de la capture, sans ajouter un tiroir ni modifier la timeline. |
| Inspecteur | Le clip Quiz et ses commandes n’existent pas dans la capture baseline | Formulaire maître dans l’Inspecteur existant, défilable; états Quiz du preset, question, choix, explication, indice, durée et CTA | La maquette compacte utilise toute la largeur et garde la commande CTA visible au bas du panneau. |

## Décisions de produit retenues

- L’indice garde son drapeau généré en CSS; une image choisie par l’utilisateur est optionnelle et remplace le drapeau. L’inspecteur doit alors prévenir que l’association automatique au motif du pays ne s’applique plus.
- Le CTA est une donnée propre au `QuizClip`, indépendante du `Draft` partagé.
- Une durée saisie hors de 5 à 15 secondes est ramenée silencieusement dans ces bornes.
- L’éclatement étend `TextClip` pour garder les calques natifs éditables et conserver le style des cartes.
- Quiz reste dans la navigation du panneau gauche; aucune entrée Quiz n’est ajoutée au menu Panneau de la vue Timeline.

## Proposition de rendu 16:9

- [Proposition 16:9 — avant révélation](./quiz-landscape-proposal.png) · [source SVG](./quiz-landscape-proposal.svg)

Cette proposition a servi de référence de conception avant implémentation. La version actuelle prend en charge la disposition paysage 16:9 en plus du format vertical 9:16. Le port 9:16 conserve le timing de `app/domain/quiz-video-hyperframes/timing.ts`; les contrats testés gardent le calcul des images et les neuf étapes temporelles.
