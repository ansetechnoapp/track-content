# Studio de montage : comprendre les usages par des cas pratiques

## Demande et statut

Le 28 octobre 2026, l’utilisateur cherche une logique pour exploiter le Studio, identifier les manques, mieux faire collaborer utilisateur et agent, et réutiliser les bibliothèques existantes. Priorité explicitement choisie : **tester la compréhension entre l’utilisateur et l’agent sur les deux parcours**, création et reprise d’une vidéo existante.

Ce document est une proposition d’étude, pas une décision d’interface, un nouveau contrat d’exécution ou un résultat de test utilisateur. Aucun montage ni rendu n’a été modifié pendant cette analyse.

## Faits examinés et limites

- `native/track-content-desktop/docs/agent-first-cli.md` décrit les versions de rendus, commentaires, lots de corrections, opérations de timeline avec contrôle de révision et atelier Texte & audio.
- `native/track-content-desktop/src/agent_cli/editing_studio/text_audio.rs` expose six recettes : `fade`, `slide`, `group_reveal`, `word_reveal`, `word_emphasis`, `frame_reveal`. Leur présence ne démontre pas la pertinence de leur sélection artistique par un agent.
- Écart précis de l’interface de commandes Timeline : `src/agent_cli/editing_studio/timeline.rs::create` initialise une composition vide ou une vidéo source ; `src/editing_studio/timeline_edit.rs::TimelineEdit` expose montage, pistes et clés, sans opération d’import/insertion libre d’un nouveau clip. Cela établit une limite de ce contrat CLI, pas une impossibilité générale de l’agent via les autres voies autorisées. L’import dans l’interface et le passage vers un montage multi-médias doivent faire partie des essais.
- Le compte rendu `memory/2026-10-25/studio-native-rush-editing.md` documente des essais de coupe, bornes, raccord, zoom et commandes partagées dans le Studio natif. Il ne qualifie pas un nouvel export complet de production.
- La qualification Texte & audio du 27 octobre documente un preview réel de six secondes et des contrôles séparés. Le scénario combinant groupes, mot-à-mot, cadre ancré et effet synchronisé reste non exercé ensemble.
- Le moteur officiel et les limites historiques sont définis dans `memory/agents/08-remotion-hyperframes.md`. Les documents de capacités doivent être confrontés au build utilisé ; leur date et leur périmètre peuvent différer.
- Contrôle effectué aujourd’hui : `node native/track-content-desktop/agent-control.mjs status` retourne `running:false`, aucune session. Aucune observation de la fenêtre actuelle ni validation ergonomique n’est revendiquée.
- `pnpm run project:registry-audit` : 13 dossiers et 13 identités dans Index/Desktop/D1, mais inventaire CapCut incompatible avec le contrat attendu. Résultat global **non vérifié**, code de sortie 1. Aucune mutation d’identité effectuée. Cause de cette incompatibilité non diagnostiquée dans cette étude.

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
| C3 — réviser une création | « Garde les images, simplifie le texte, ralentis ce passage » | La nouvelle version traite les trois contraintes et conserve les choix non concernés. |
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

Pour chaque échec, conserver la demande exacte, l’interprétation de l’agent, le résultat visible et la correction souhaitée. Classer ensuite la cause : méthode agent, information absente, ressource introuvable, interaction d’interface ou capacité moteur. La priorité de développement dépendra des blocages observés, de leur impact et de leur récurrence.

## Suite proposée

Commencer par C1 et R1, puis une seule petite boucle de correction sur chaque support. Étendre la matrice après ces premiers résultats. Aucun succès d’utilisation ni amélioration ergonomique n’est établi par la rédaction de cette proposition.
