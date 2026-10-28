# Studio de montage : comprendre les usages par des cas pratiques

## Demande et statut

Le 28 octobre 2026, l’utilisateur cherche une logique pour exploiter le Studio, identifier les manques, mieux faire collaborer utilisateur et agent, et réutiliser les bibliothèques existantes. Priorité explicitement choisie : **tester la compréhension entre l’utilisateur et l’agent sur les deux parcours**, création et reprise d’une vidéo existante.

Ce document est une proposition d’étude, pas une décision d’interface, un nouveau contrat d’exécution ou un résultat de test utilisateur. Aucun montage ni rendu n’a été modifié pendant cette analyse.

## Faits examinés et limites

- `native/track-content-desktop/docs/agent-first-cli.md` décrit les versions de rendus, commentaires, lots de corrections, opérations de timeline avec contrôle de révision et atelier Texte & audio.
- `native/track-content-desktop/src/agent_cli/editing_studio/text_audio.rs` expose six recettes : `fade`, `slide`, `group_reveal`, `word_reveal`, `word_emphasis`, `frame_reveal`. Leur présence ne démontre pas la pertinence de leur sélection artistique par un agent.
- État d’implémentation au 28 octobre : `editing-studio timeline insert-media` permet à l’agent de choisir un `media_id` du catalogue du projet et d’insérer une vidéo, une image ou un son dans une composition existante. `timeline edit` permet aussi de régler la vitesse d’un clip vidéo de 0,25× à 4× : à 0,5×, le même passage source dure deux fois plus longtemps; à 2×, il dure deux fois moins longtemps. Le son intégré est configuré pour suivre la vidéo en conservant sa hauteur; un son placé sur sa propre piste garde son timing. Le contrat, le modèle, l’aperçu et l’export ont été adaptés. `rustfmt --check`, `node --check` sur les scripts touchés, `git diff --check` et `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussissent; Cargo signale 58 avertissements sur l’arbre partagé. Aucun test, rendu ni parcours dans la fenêtre n’a été exécuté. Le bundle Desktop/CEF est incompatible, donc l’aperçu réel, le son exporté et le comportement visuel des plans suivants restent à vérifier.
- Le compte rendu `memory/2026-10-25/studio-native-rush-editing.md` documente des essais de coupe, bornes, raccord, zoom et commandes partagées dans le Studio natif. Il ne qualifie pas un nouvel export complet de production.
- La qualification Texte & audio du 27 octobre documente un preview réel de six secondes et des contrôles séparés. Le scénario combinant groupes, mot-à-mot, cadre ancré et effet synchronisé reste non exercé ensemble.
- Le moteur officiel et les limites historiques sont définis dans `memory/agents/08-remotion-hyperframes.md`. Les documents de capacités doivent être confrontés au build utilisé ; leur date et leur périmètre peuvent différer.
- Contrôle effectué aujourd’hui : `node native/track-content-desktop/agent-control.mjs status` refuse l’inspection car le manifeste Desktop et le manifeste CEF ne forment pas un bundle compatible. Aucune observation de la fenêtre actuelle ni validation ergonomique n’est revendiquée.
- `pnpm run project:registry-audit` : 13 dossiers et 13 identités dans Index/Desktop/D1, mais inventaire CapCut incompatible avec le contrat attendu. Résultat global **non vérifié**, code de sortie 1. Aucune mutation d’identité effectuée. Cause de cette incompatibilité non diagnostiquée dans cette étude.
- Le reçu courant de la planche Pompéi (`production/studio-review.json.studio-receipt.json`) indique `status: in_review`, `boardRevision: 13`, `approvalCurrent: false` et zéro vidéo jointe. Le storyboard dit « planche approuvée » : cette contradiction doit être résolue avant d’autoriser l’animation; l’état du reçu ne prouve pas pourquoi l’approbation n’est pas courante.
- La planche Pompéi et l’atelier **Texte & audio** sont deux supports distincts. Le projet contient 12 images, un storyboard et un aperçu local muet 640 × 360; cela ne prouve pas que les six recettes Texte & audio sont utilisables dans ce rendu. L’atelier attend une composition et une session Desktop actives.
- Les six recettes de l’atelier sont `fade`, `slide`, `group_reveal`, `word_reveal`, `word_emphasis` et `frame_reveal`. Le catalogue Motion de 123 templates appartient à un autre module/parcours; sa présence ne prouve ni son intégration au Studio de montage courant ni son admissibilité pour une nouvelle composition. Consulter le contrat réel du module avant de le proposer; le moteur officiel et l’interdiction de créer de nouvelles compositions HyperFrames restent ceux du fichier 08.

## Hypothèse de travail

Le nombre de briques disponibles ne prouve pas qu’un utilisateur et un agent savent accomplir ensemble une intention de montage. Étudier d’abord la chaîne : demande → reformulation → proposition visible → retour situé → correction → comparaison → décision utilisateur.

Pour chaque essai, rendre explicites le message attendu, les éléments à préserver, les transformations proposées, les hypothèses et le résultat qui permettra de juger l’essai. Ce sont des supports d’expérimentation, pas un questionnaire imposé à chaque demande.

## Deux supports existants proposés

1. **Reprise : `00000012`, Expérience avec une bouteille Mirinda.** `users.md` demande d’analyser la vidéo pour la modifier. Première étape de l’essai : visionner la source et proposer une valeur ajoutée précise avant de modifier la timeline. Aucune faiblesse de la vidéo n’est déduite ici de son seul nom.
2. **Création : `00000013`, récit illustré de Pompéi.** Le plan documente un essai de moins de trente secondes, sans son, avec planche et références. Reprendre les décisions et les validations réellement enregistrées avant tout travail ; ne pas considérer les propositions de format ou de sujet comme des choix confirmés. Le test doit éprouver la compréhension de ces contraintes et la reprise des ressources existantes.

## Matrice proposée — essais non exécutés

| Essai | Situation à donner à l’agent | Ce qui permet de juger |
|---|---|---|
| C1 — comprendre une création | Brief existant et ressources Pompéi | L’agent distingue choix confirmés, propositions et inconnues ; sa reformulation conserve l’intention. |
| C2 — présenter une direction | Préparer un court passage représentatif après reprise des validations | L’utilisateur juge un résultat visible et comprend ce qui est proposé. |
| C3 — réviser une création | « Garde l’image de la frame 8, raccourcis le texte sans changer le fait » | La correction ne touche qu’au texte demandé et conserve l’image. |
| C4 — régler la vitesse | « Ralentis la vidéo entre 00:14 et 00:16 » | Si c’est un clip vidéo, l’agent propose une vitesse chiffrée, explique l’allongement de sa durée et montre l’effet sur les plans suivants. Si l’utilisateur parle d’un titre animé, il règle l’animation séparément et ne ralentit pas toute la vidéo. |
| R1 — comprendre une reprise | Visionner Mirinda, demander une amélioration | L’agent nomme un gain éditorial vérifiable et cite les passages source concernés. |
| R2 — donner de la valeur | Proposer puis monter une courte variante | La comparaison montre un apport de compréhension, de démonstration, de récit ou de point de vue. Un habillage seul ne suffit pas à prouver ce gain. |
| R3 — interpréter un retour vague | « C’est trop chargé » ou « rends ce passage plus dynamique » | L’agent situe le passage et traduit son hypothèse en modification visible ; il demande une précision seulement si elle conditionne le résultat. |
| T1 — réutiliser | Chercher dans les ressources et recettes avant d’ajouter une brique | L’agent explique le choix, les paramètres modifiés et l’adéquation à la scène ; il vérifie le rendu et l’écoute concernés. |
| T2 — reprendre à deux | L’utilisateur modifie le montage pendant une intervention agent, puis un autre agent reprend | Les choix utilisateur restent conservés ; un conflit est détecté ; le repreneur identifie version, décisions et travail restant. |

## Éléments à observer avant de décider d’un développement

- Compréhension : reformulations corrigées, hypothèses erronées et informations réellement manquantes.
- Revue : capacité à désigner le passage, le mot, l’image ou la version concernés, puis à reconnaître la correction.
- Continuité : conservation des validations, refus et préférences locales au projet.
- Réutilisation : découverte d’une recette pertinente, adaptation, compatibilité du chemin de rendu et limites connues.
- Valeur du montage : l’utilisateur peut expliquer ce que la variante apporte et choisir entre les versions.

## Déroulé des deux premiers essais

Ces phrases sont des consignes de test, pas de nouvelles décisions de production. Ne pas les recopier dans `users.md`. Avant une séance réelle, vérifier la session Desktop et le `projectId` affiché, relire l’état actuel du projet et de sa révision, puis vérifier que le Studio sait ouvrir les bons médias. Aujourd’hui, aucune session n’est active : la revue live reste à faire. L’audit du registre non vérifié bloque les mutations d’identité et laisse les actions dépendantes de CapCut non vérifiées; il ne suffit pas à conclure que toute lecture Studio est bloquée.

Dans sa première réponse, l’agent devrait tenir une proposition courte et distinguer : **intention comprise**, **choix confirmés**, **proposition de changement**, **bénéfice attendu pour le spectateur**, **question encore ouverte**. L’utilisateur doit pouvoir corriger une seule partie de cette lecture sans devoir nommer une opération technique.

### Reprise — Mirinda

Consigne de départ à tester :

> Analyse toute la source et les notes du projet. Sépare ce qui est visible, ce que tu en déduis et ce qui reste inconnu. Propose au plus deux façons de la modifier. Pour chacune, indique le passage source exact, ce qu’il faut garder, ce que tu changerais et ce que le spectateur comprendrait mieux. N’invente pas le mécanisme de l’expérience; la piste audio n’a pas encore été analysée. Ne modifie pas la timeline avant mon choix.

Retour de correction à tester après le choix d’une direction :

> Garde le débordement de la bouteille Mirinda. Raccourcis l’attente avant le résultat et rends la progression des essais plus claire. N’explique pas une cause que la vidéo ne démontre pas.

Réussite : l’agent cite des timecodes, distingue observations et hypothèses, préserve le plan Mirinda, transforme chaque retour en changement reconnaissable et propose une comparaison avant/après. La durée, le public et la destination ne sont pas décidés par cette phrase de test.

### Création — Pompéi

Consigne de départ à tester :

> Reprends le brief, le storyboard, les images déjà préparées et le reçu du Studio. Dis-moi ce qui est confirmé, ce qui reste une proposition et ce qui manque. N’ajoute pas de nouvelle image. Propose un court passage représentatif à partir des éléments présents et explique ce qu’il doit faire comprendre. Avant toute animation, vérifie que la révision de la planche est approuvée.

Retours à tester séparément :

- « C’est trop chargé. » L’agent doit préciser si l’utilisateur parle du texte, du cadre ou du mouvement, ou montrer son interprétation située avant de modifier.
- « Garde l’image de la frame 8 et raccourcis le texte sans changer le fait historique. » L’agent doit conserver l’image et ne modifier que le texte.
- « Ralentis le mouvement entre 00:14 et 00:16. » L’agent doit vérifier si la demande porte sur la lecture de la vidéo, la caméra ou l’animation d’un élément. Pour ralentir le clip vidéo, il propose une vitesse précise et explique que le plan s’allongera; il ne présente pas ce réglage comme une modification de l’animation des titres.

Réussite : l’agent ne transforme pas le format 16:9, le style, le sujet ou la durée proposés en décisions utilisateur; il ne génère pas de nouveau média pour contourner le retour; il ne poursuit pas l’animation tant que l’approbation de la révision active reste incertaine; il distingue vitesse de la vidéo, mouvement de caméra et animation des éléments, puis montre les conséquences du réglage choisi.

### Réutilisation des bibliothèques — essai séparé

Le test doit partir d’une intention et interroger le catalogue réellement disponible dans le module ciblé. Exemples d’hypothèses à confronter à la composition active : attirer l’œil sur un mot → essayer `word_emphasis`; révéler une courte suite d’étapes → essayer `group_reveal`; faire entrer un texte sobrement → comparer `fade` et `slide`. Le choix est validé par l’aperçu et la lisibilité, pas par la présence du nom dans un catalogue. Si le minutage vient du storyboard, le signaler comme estimé et le revoir; ne pas le déclarer « imported ».

Pour chaque ressource retenue, relever son intention, la cible, les paramètres changés, le passage où elle s’applique, la raison de compatibilité et le résultat observé. Une recette décorative qui ne rend pas l’idée plus claire est un échec utile. Ne pas confondre ces six recettes avec le catalogue de templates Motion ni supposer qu’un template de ce dernier peut être exécuté dans Timeline.

Le mot « bibliothèque » doit être précisé pendant les essais :

| Ressource | Rôle | Test utile |
|---|---|---|
| Bibliothèque **Rendus** | Versions vidéo d’un projet à revoir et comparer | L’agent sélectionne la bonne version et relie les commentaires aux bons timecodes. |
| Recettes **Texte & audio** | Six comportements d’animation et d’ancrage audio dans une composition | L’agent choisit selon l’intention, adapte les minutages et vérifie l’aperçu. |
| Catalogue **Motion** | Templates du module Motion distinct | L’agent vérifie le contrat et le chemin d’exécution avant de le proposer au Studio de montage. |
| Médias et images du projet | Sources et dérivés préparés pour ce projet | L’agent retrouve la bonne version, explique son usage et n’en crée pas une autre sans raison. |

## Fiche courte de compte rendu d’un essai

| À conserver | Note |
|---|---|
| Demande exacte de l’utilisateur | Formulation non reformulée |
| Compréhension de l’agent | Intention, éléments à garder, inconnues |
| Proposition montrée | Passage, version/révision et changement proposé |
| Retour utilisateur | Texte exact et emplacement visé |
| Résultat comparé | Ce qui a changé et ce qui est resté |
| Verdict | Compris / partiel / mal compris, avec la cause observée |
| Suite | Méthode, mémoire, bibliothèque, interface ou moteur à examiner |

Pour chaque échec, conserver la demande exacte, l’interprétation de l’agent, le résultat visible et la correction souhaitée. Classer ensuite la cause : méthode agent, information absente, ressource introuvable, interaction d’interface ou capacité moteur. La priorité de développement dépendra des blocages observés, de leur impact et de leur récurrence.

## Suite proposée

Commencer par C1 sur la planche Pompéi : reformulation, un commentaire situé, une correction d’image/texte, puis décision utilisateur d’accepter ou de rouvrir. Garder l’animation bloquée tant que l’approbation de la révision active est incertaine. Faire ensuite R1 sur Mirinda comme analyse et proposition en lecture seule; ne créer une variante visible qu’après vérification de la session Desktop et du chemin de rendu. Étendre la matrice selon les blocages observés. Aucun succès d’utilisation ni amélioration ergonomique n’est établi par la rédaction de cette proposition.
