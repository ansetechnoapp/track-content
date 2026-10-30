# Deux éditeurs synchronisés — 30 octobre 2026

Statut : une première séparation fonctionnelle est implémentée dans le code local. Le contrat complet ci-dessous reste la cible; les limites et le périmètre réellement livré sont détaillés dans « État de l’implémentation ».

## Décision

Montage vidéo et Timeline doivent posséder leurs comportements, outils, sélection, navigation, zoom et historique d'interaction propres. Le booléen de présentation `expanded_timeline` ne constitue plus la cible fonctionnelle. Les deux éditeurs se synchronisent automatiquement par interprétation des opérations, avec un résultat audiovisuel cohérent.

## Responsabilités proposées

| Action | Montage vidéo | Timeline |
| --- | --- | --- |
| Organisation | Séquences narratives, ordre des plans, raccords | Calques, superpositions, groupes de composition |
| Déplacement | Insertion et réorganisation avec propagation temporelle explicite | Positionnement libre; propagation seulement sur commande |
| Durée | Rognage, coupe, suppression avec ou sans fermeture du vide | Bornes locales, décalages et synchronisation des éléments |
| Animation | Résultat visible; composition liée représentée comme séquence | Propriétés, images clés, courbes et manipulation des calques |
| Sélection | Plans et séquences | Calques, clips, propriétés et images clés |

La table définit les responsabilités visées sous la décision utilisateur de séparation. Une première partie est maintenant livrée; voir la section suivante.

## État de l’implémentation

Le modèle de composition v7 ajoute un ordre narratif explicite. **Montage vidéo** ouvre le panneau **Séquences** par défaut : l’utilisateur crée une séquence depuis le clip sélectionné, ajoute des clips sélectionnés, puis change leur ordre avec les flèches. L’ordre peut traverser plusieurs calques; chaque clip garde son calque. Le réordonnancement recalcule les débuts des membres sans déplacer les éléments libres. Le rognage, le split, le changement de vitesse et la suppression d’un membre mettent à jour la même séquence; une suppression compacte cette seule séquence. Un overlay explicitement lié suit le déplacement temporel de son plan en gardant son calque; sa suppression le laisse à sa dernière position et le détache.

**Timeline** conserve le placement libre, les calques et l’édition des propriétés/images clés. Un clip de séquence déplacé horizontalement y change d’ordre narratif; le rognage recalcule ses voisins. Le changement de calque d’un membre est bloqué pour éviter de séparer l’ordre de son placement. Les clips libres peuvent bouger sans ripple, mais une opération qui les ferait chevaucher un membre sur le même calque est refusée.

Les deux modes éditent la même composition canonique. Une édition de séquence est appliquée sur une copie, validée, puis inscrite dans l’historique d’annulation et la révision de composition; l’autre vue lit immédiatement les mêmes débuts et calques. La migration d’une composition de schéma 6 crée une composition v7 sans inventer d’ordre : l’utilisateur choisit explicitement les clips à mettre en séquence.

Les captures post-build de [Montage vidéo](implementation-5bcfb5ce/montage-video/editing-studio-montage-video.png) et de [Timeline](implementation-5bcfb5ce/timeline/editing-studio-timeline.png) utilisent le même bundle diagnostique `5bcfb5ce49fec58507a8d67193ab588e40613d95295877d42225a3cbf3fb90da` (SHA-256 exécutable `b7321367ac924e0d2aacd056c3b09cc38ff570407ba810c1d59bf30426189f0b`), la même fixture synthétique et un viewport de 1920 × 1028. Les manifestes confirment une révision de fixture inchangée et aucun plan d’agent créé; les deux captures ont été inspectées visuellement. Le canevas d’aperçu reste vide car la fixture n’inclut aucun vrai média; ces captures ne qualifient pas la lecture WebView2.

### Limites à fermer pour atteindre la cible complète

- Une séquence porte un ordre de clips. Un overlay explicitement lié à un plan suit son décalage en gardant son calque; un overlay libre reste à son instant d’origine. Un groupe qui relierait deux séquences ou un audio ancré à un passage est refusé. Si plusieurs membres d’une même séquence sont liés, ils doivent subir le même décalage pour être réordonnés ensemble.
- Les deux vues partagent encore `CompositionEditorState`, le sélecteur et la Timeline centrale. Les sélections, zooms, outils et historiques d’interaction ne sont pas isolés par éditeur.
- Les opérations de séquence et les gestes libres n’utilisent pas encore tous le même journal typé avec origine, ID idempotent et révision attendue. La composition canonique évite deux documents concurrents, mais la reprise/convergence après une édition concurrente reste à qualifier.
- Les captures vérifient les pixels egui, pas les clics, glisser-déposer, annulations, lecture WebView2 ni le paquet Release. Les tests automatisés n’ont pas été exécutés pour cette livraison.

## Interprétation automatique

Conserver une autorité de persistance et de rendu, avec deux projections éditables distinctes. Éviter deux sauvegardes concurrentes qui remplacent intégralement le document. Chaque intention passe par un adaptateur propre à l'éditeur et une transaction de domaine versionnée.

- Identités stables : séquence, occurrence de média, clip, calque, groupe et clé. Une coupe conserve la filiation des nouveaux éléments.
- Journal : origine, identifiant d'opération unique, révision attendue et transformation temporelle. Appliquer une opération une seule fois; ne jamais réinjecter sa projection comme une nouvelle édition.
- Montage vers Timeline : insertion, déplacement et suppression produisent une transformation explicite des intervalles. Les éléments attachés à la séquence suivent cette transformation; les éléments globaux ne bougent que selon leur règle d'ancrage.
- Coupe : répartir les éléments et clés sur les deux fragments, recaler leurs temps locaux et préserver la valeur évaluée ainsi que la courbe au raccord. Ne pas réinitialiser l'animation.
- Rognage : préserver les données hors plage pour permettre le retour arrière; distinguer temps source, temps local et temps du montage.
- Timeline vers Montage : reconstruire les séquences représentables; représenter une superposition complexe comme composition liée éditable. Ne jamais aplatir en supprimant les calques ou en remplaçant les médias par un export.
- Changements de vitesse : convertir les temps par une correspondance source/local/montage; le traitement des inversions et variations non linéaires doit être spécifié avant leur prise en charge.
- Ambiguïté : préserver le dernier état valide et afficher le conflit local. Aucune interprétation automatique ne peut choisir silencieusement entre deux intentions incompatibles.
- Annulation : une édition et sa synchronisation forment une transaction atomique annulable depuis l'éditeur d'origine. Un changement d'onglet ne crée pas d'édition.

L'interprétation est déterministe pour les opérations de montage. Aucun service IA ni appel payant n'est nécessaire pour convertir les temps et les identités.

## Architecture visée

Séparer les contrôleurs et états d'interaction Montage/Timeline; partager les primitives de médias, le modèle de rendu, la persistance et les transactions. Isoler la traduction des intentions et la projection narrative dans des modules de domaine indépendants de l'UI. Migrer les compositions existantes sans inventer d'associations : une séquence complexe peut rester un groupe lié tant que ses ancrages ne sont pas établis.

## Maquettes pré-code

Les images suivantes sont des propositions fondées sur les captures baseline du même build diagnostique (`SHA-256 0ac077…`), à 1920 × 1028. Les deux écrans de référence utilisent une fixture synthétique; les propositions le signalent aussi. Les textes, commandes et états nouveaux sont intentionnels et décrits ici, ils ne sont pas présentés comme le comportement existant.

| Page | Proposition | Capture baseline correspondante |
| --- | --- | --- |
| Montage vidéo | [Séquence narrative](proposal-montage-video.png) | [Montage vidéo](baseline/montage-video/editing-studio-montage-video.png) |
| Timeline | [Composition et animation](proposal-timeline.png) | [Timeline actuelle](baseline/timeline/editing-studio-timeline.png) |

Les deux propositions utilisent le même état synthétique : vidéo 0–4 s, image 4–8 s, texte 8–12 s et audio 12–16 s. Montage affiche les trois éléments visuels dans l'ordre narratif, plus sa piste audio; Timeline conserve les mêmes bornes sur des calques distincts. Le titre a trois clés en position X et trois en opacité, aux images visibles 8, 10 et 12 secondes. La valeur « Aucune clé » s'affiche pour les autres propriétés. Chaque proposition est rendue en 1920 × 1028; la lecture des contrôles et glyphes a été relue à la taille native.

### Montage vidéo

La liste Séquence ordonne les occurrences narratives. Le bouton **Médias** ouvre le sélecteur; **Ajouter depuis Médias**, le glisser et la coupe agissent sur cette liste. Le mode ripple enlève l'intervalle sur les seuls membres de la séquence. L'audio lié garde son ancrage de séquence. L'Inspecteur règle l'occurrence sélectionnée et annonce la portée des coupes. Aucun clip global ou calque libre ne suit une coupe sans appartenance explicite.

### Timeline

Les clips gardent des positions temporelles libres et se manipulent sur leurs calques. Déplacer un clip n'entraîne pas les autres. L'Inspecteur expose la transformation; les sous-lignes position X et opacité illustrent les clés par propriété. Les contrôles proposent aussi l'échelle, la rotation, les courbes, le verrouillage, la visibilité et la sourdine. Le mouvement est direct, sans animation de déplacement pilotée par l'interface.

### Synchronisation entre les vues

La pastille commune indique synchronisé, en cours ou conflit, et le numéro de révision confirmé. Un changement d'onglet ne produit aucune écriture. Chaque vue soumet une intention typée avec son origine et sa révision; après validation/persistance, l'autre se recalcule depuis la composition canonique.

| Intention | Interprétation dans l'autre vue |
| --- | --- |
| Réordonner/couper avec ripple dans Montage | Traduire l'ordre en temps de séquence; déplacer uniquement les éléments ancrés et recaler les animations sur le temps local de clip. |
| Déplacer/rogner un calque dans Timeline | Mettre à jour le temps de l'occurrence correspondante; conserver l'ordre de séquence sauf déplacement explicite avant/après. |
| Superposition ou groupe sans équivalent narratif | Représenter par un bloc de composition lié dans la séquence, conservant les membres séparés à l'ouverture Timeline. |
| Édition hors séquence/ancrage inconnu ou révision concurrente | Garder le dernier document valide et présenter le conflit à l'endroit de l'action; ne pas déplacer silencieusement les clips. |

Les positions et sources restent en microsecondes entières; les conversions de vitesse utilisent la formule du modèle pour chaque média. Les intervalles source hors rognage demeurent récupérables. Le mapping des clés au raccord doit conserver la valeur évaluée et l'interpolation des courbes de chaque segment. Les ID d'opération dédupliquent les reprises et empêchent les échos de projection.

## Critères de qualification

1. Deux surfaces avec manipulations effectivement différentes, documentées par maquettes et scénarios.
2. Aller-retour entre éditeurs sans perte de médias, calques, clés, audio, visibilité ou verrouillage.
3. Coupe, rognage, déplacement, suppression et annulation vérifiés avec animations au raccord et éléments attachés/globaux.
4. Même résultat évalué avant/après une projection sans édition; absence de boucle de synchronisation.
5. Révisions concurrentes rejetées ou conciliées explicitement, sauvegarde atomique et reprise après interruption.
6. Qualification sur fixtures isolées avant toute migration des montages de production.

## Limites actuelles

Les modes partagent encore `composition_editor_ui`, `CompositionEditorState`, le sélecteur et la Timeline centrale; les panneaux et les règles de manipulation changent selon la vue, mais sélection, zoom, outils et historique d’interaction ne sont pas isolés. Les captures post-build ci-dessus montrent l’agencement et la fixture, pas les clics, glisser-déposer ni la lecture WebView2. La capture précédente de 160 × 28 n’est pas utilisée comme preuve.

Une séquence ordonne les clips et ne déplace un overlay que si l’utilisateur l’a explicitement lié à un plan. Les clips libres sur d’autres calques restent à leur position; un groupe lié ne peut pas relier deux séquences. Les membres d’un même groupe situés dans la séquence doivent subir le même décalage, sinon le réordonnancement est refusé. Le journal typé, l’idempotence par identifiant d’opération et la résolution des éditions concurrentes restent à concevoir. Les tests automatisés, les gestes GUI et le paquet Release ne sont pas qualifiés dans cette livraison.

## Risques de migration et travaux restants

- Le schéma 6 conserve les identifiants de clips et de pistes mais ne contient pas d'objet séquence ni d'ordre narratif stable. Les groupes liés sont des listes sans identifiant propre. Une migration doit signaler les cas superposés ambigus, sans leur inventer un ordre narratif.
- La commande générale de suppression avec propagation traverse les différents types de clips sur toutes les pistes. La suppression d’un membre narratif utilise maintenant le reflow limité à sa séquence; les autres parcours ripple doivent garder une portée explicite pour ne pas déplacer un habillage ou une musique globale.
- Les clés sont locales au clip; les opérations de coupe créent de nouveaux identifiants. La filiation et la continuité de l'interpolation au raccord nécessitent un contrat et des vérifications dédiés avant la synchronisation.
- Le glisser Timeline des clips libres mute encore les clips directement et gère l'historique séparément des validations `TimelineEdit`. Le point de convergence reste la transaction de domaine, afin que les deux éditeurs obtiennent les mêmes contrôles d'état, d'annulation et de sauvegarde.
- Le stockage vérifie déjà la révision en transaction SQLite; la journalisation d'opérations idempotentes et leur origine éditoriale restent à concevoir avant les reprises après interruption.
- `agent-control.mjs status` ne détectait aucune session Desktop utilisateur; le harnais diagnostique isolé a donc fourni les deux captures synthétiques correspondantes au build courant. Ces PNG ne qualifient pas la session utilisateur ni l'aperçu WebView2.
