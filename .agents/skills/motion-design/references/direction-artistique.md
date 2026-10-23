# Direction artistique et composition

Lire pour une nouvelle direction, une refonte ou un problème de lisibilité. Les nombres ci-dessous sont des points de départ de conception, pas des limites techniques ni un style universel.

## 1. Concevoir le message avant la décoration

Résumer le propos en une phrase et choisir ce qui peut être **montré** : un avant/après, un chemin raccourci, un ensemble qui s'organise, un objet qui change d'échelle, une relation causale. Une succession de textes reformulant la voix ne remplace pas une démonstration visuelle.

| Message | Métaphore visuelle possible | Test de compréhension |
|---|---|---|
| Réduire la friction | Un trajet à détours devient un chemin direct | Le spectateur voit-il ce qui a été supprimé ? |
| Rassembler | Des éléments identifiés convergent vers un contenant | Sait-il ce que représente chaque élément ? |
| Gagner du temps | Deux actions comparables, même départ, arrivées distinctes | Les durées et l'échelle sont-elles honnêtes ? |
| Comprendre une relation | Cause, connexion puis conséquence | Peut-il retrouver l'ordre sans la voix ? |
| Révéler une capacité | Une action produit un résultat visible | Le résultat prouve-t-il la promesse annoncée ? |

Écarter la métaphore si elle rend le fait moins précis. Pour une interface réelle, préserver ses commandes et son comportement; toute simplification illustrative doit être consignée comme telle.

## 2. Rechercher et extraire des références utiles

Pour une nouvelle vidéo ou une refonte, suivre le protocole de recherche créative du [fichier 03](../../../../memory/agents/03-video-capcut-medias.md#recherche-créative-avant-conception) avant d’arrêter le style. Examiner des sources pertinentes dans plusieurs domaines; les références animées sont nécessaires quand il faut décider du rythme ou des trajectoires. La recherche sert à ouvrir plusieurs voies, tester leur adéquation au récit et construire un langage propre à cette production.

Sur les passages représentatifs observés, noter :

- le sujet dominant, sa taille dans le cadre et le vide qui l'entoure;
- le nombre de niveaux typographiques, les alignements et les longueurs de ligne;
- le début, l'accent et la stabilisation de chaque geste important;
- l'objet ou la direction conservés au raccord;
- le rôle du son, les moments de respiration et la densité des événements.

Consigner des preuves et leurs temps, puis une décision transférable. « À ce raccord, le cercle reste au même endroit et devient le bouton » est une observation utile. « C'est fluide et moderne » ne dit rien de reproductible. Ne pas déduire la vitesse ou l'overshoot d'une image isolée; la revue temporelle est décrite dans [Critique visuelle](critique-visuelle.md).

Comparer les pistes prévues par la règle du fichier 03; chacune doit dire ce qui sera montré, avec quelles matières et par quel type de transformation. Retenir celle qui explique le mieux le propos et justifier un écart original aux références. Les références alimentent une idée; elles ne deviennent pas un modèle à recopier.

## 3. Choisir une signature cohérente

| Direction possible | Composition et matière | Mouvement cohérent | Piège courant |
|---|---|---|---|
| Éditoriale calme | Typographie dominante, vide généreux, formes simples | Masques, transferts d'objet, décélérations sobres | Remplir le vide de particules ou de flottements concurrents |
| Explication précise | Contrastes nets, diagrammes et données organisés | Connexions causales, étapes séparées, mise au point | Faire bouger tout le schéma pendant sa lecture |
| Ludique | Silhouettes expressives, palette limitée, rythme contrasté | Anticipation, overshoot mesuré, réaction du personnage | Le même rebond sur texte, décor et données |
| Produit matériel | Sujet volumique, lumière et cadrage crédibles | Caméra mesurée, rotations continues, reveal de détail | Simuler une 3D approximative au-delà des capacités disponibles |

Choisir en fonction du sujet et du brief. « Premium » ne signifie pas forcément noir, doré, verre, glow, cartes arrondies ou police géométrique. Une composition sobre et exacte peut être plus convaincante qu'une matière compliquée.

## 4. Construire un système court

Définir des tokens et leurs rôles : fond, texte principal/secondaire, accent, taille hero/titre/corps/légende, espacements, rayons, traits, ombres. Une couleur d'accent porte une action ou une idée reconnaissable d'un plan à l'autre.

Exemple de base pour un film éditorial 1920 × 1080, **à adapter** :

| Token | Exemple | Rôle |
|---|---|---|
| Fond / encre / accent | `#F4F0E8` / `#22201D` / `#D86A3C` | Lecture et point d'attention |
| Corps | 32 / 48 / 80 / 128 px | Légende / corps / titre / hero |
| Espacement | 8 / 16 / 24 / 40 / 64 / 96 px | Rythme des regroupements |
| Trait | 2 / 4 / 6 px | Secondaire / normal / accent |
| Rayon | 0 / 12 / 24 px | Formes et contenants compatibles |

Le style vient de leur emploi, pas de la reprise littérale de ces valeurs. Garder les tokens en unités de conception; une preview plus petite applique une mise à l'échelle globale, sans réinventer les corps ni les marges.

## 5. Composer les images clés

Définir une zone utile selon le canal et ses recouvrements connus. Une marge de 5–8 % peut servir de départ lorsque rien n'est spécifié; elle ne garantit pas les safe zones d'une plateforme. Vérifier le vrai contexte de diffusion.

Pour chaque image clé :

1. Choisir un sujet dominant, une information secondaire et les supports nécessaires.
2. Poser une ligne d'alignement ou un axe; grouper les éléments qui appartiennent à la même idée.
3. Réserver le vide au trajet des objets et au prochain reveal.
4. Vérifier l'image en miniature : le premier point du regard doit être évident.
5. Vérifier au format de consultation visé : les détails utiles restent-ils lisibles ?

Une scène qui contient beaucoup d'informations peut les révéler successivement. Ne pas réduire tous les caractères pour faire rentrer le texte. Réécrire, segmenter ou déplacer une information vers un autre beat.

## 6. Typographie dessinée et mesurée

Choisir les polices réellement disponibles, vérifier les graisses et les caractères français avant la mesure. Traiter les retours à la ligne comme une décision de composition : grouper le sens, éviter un mot isolé en dernière ligne et préserver les termes liés.

- Réserver des blocs stables aux nombres et à leurs unités; les labels ne se déplacent pas avec le compteur.
- Pour une colonne de valeurs, choisir une police avec chiffres tabulaires ou une méthode de placement à chasse stable; vérifier le résultat, ne pas présumer que le Canvas hérite de propriétés CSS.
- Mesurer la phrase avec la police finale. Surlignage, curseur, bulle et masque utilisent ces mesures; le texte ne doit pas dépendre d'un `maxWidth` qui le comprime silencieusement.
- Animer par mots ou lignes selon le sens. Un stagger par lettre est pertinent pour un mot court; sur un paragraphe, il retarde la lecture et fragmente l'idée.
- Garder les mots lisibles durant le maintien. Faire vivre leur contenant ou un support plutôt que déformer la phrase en continu.

La finition typographique normative est dans le fichier 03; [Patterns Canvas](canvas-patterns.md) traite son implémentation.

## 7. Fiche de direction minimale

Réutiliser les documents de préproduction en place. Si aucune structure n'existe, ce canevas suffit :

```text
Message / public / contexte :
Faits confirmés / hypothèses :
Direction en une phrase :
Palette et rôle de l'accent :
Police, niveaux et alignements :
Silhouettes, traits et matière :
Vocabulaire de mouvement et de raccord :
Images clés à vérifier :
Risque à prototyper :
Références observées / principes retenus / différences choisies :
```
