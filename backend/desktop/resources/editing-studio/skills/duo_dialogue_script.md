# Skill Texte & Voix : Script Duo asymétrique

## Intention

Un Duo n'est pas deux narrateurs qui se relaient. Il sert à mettre une thèse à l'épreuve : l'un affirme, l'autre vérifie, conteste ou reformule. Ce skill règle l'écriture d'un dialogue à deux voix Gemini 3.8 pour qu'il porte de l'information à chaque réplique. Le format podcast bavard, la discussion libre à la NotebookLM et l'enthousiasme de convenance sont interdits : sans conflit éditorial, le script reste en voix unique (`human_voice_direction`).

## Choisir l'architecture selon la niche

| Architecture | Archétype de niche | Rôles | Part de parole |
| --- | --- | --- | --- |
| `bench_duel` | `product_review_comparison` | **Analyste** (chiffres, preuves, tableaux) contre **Pragmatique** (usage réel, coût, ce qui casse) | 60/40 |
| `investigation_tandem` | `documentary_investigation` (documentaire, cyber) | **Enquêteur** (faits, chronologie, sources) et **Contradicteur** (doutes, alternatives) | 70/30 |
| `explainer_curious` | `education_tutorial` (ingénierie, éducation) | **Expert** (explication en une idée) et **Curieux** (question concrète, reformulation) | 65/35 |

Locuteur 1 tient toujours le rôle dominant. Le rôle de chaque voix reste constant sur tout l'épisode.

## Les sept lois mécaniques

1. **Asymétrie des tours.** Alterner une réplique brève (4 à 12 mots) et une réplique longue (20 à 55 mots). Deux répliques de longueur voisine sur cinq tours de suite forment un ping-pong monotone.
2. **Plafond de 75 mots par tour.** Au-delà, scinder en deux répliques séparées par une relance de l'autre voix, ou repasser en narration solo pour ce passage.
3. **Liste noire béni-oui-oui.** Jamais « excellente question », « tout à fait », « c'est fascinant », « absolument ». Un accord se prouve par un fait ajouté, pas par un compliment.
4. **Rebond lexical.** Chaque réplique reprend un mot, un chiffre ou une expression de la précédente pour le contredire, le préciser ou le chiffrer. Une réplique qui pourrait suivre n'importe quelle autre est à réécrire.
5. **Hook Duo.** 3 à 4 répliques, 48 mots au plus, 19 secondes au plus. Vérifier la durée avec `editing-studio audio voice plan` (`estimatedDurationSec`) au lieu de la supposer; le premier visuel apparaît dans la première seconde et demie.
6. **Synchronisation visuelle.** Chaque changement de locuteur déclenche un micro-événement visuel (surbrillance d'une ligne de tableau, compteur, bascule de face-à-face). Le noter dans `docs/shot-list.v1.json` (contrat `visual-shot-list.v1`) via `timingCues` : `{ "offsetMs", "action", "element" }`, un cue par réplique clé.
7. **Syntaxe et voix.** Une réplique par ligne, préfixée `Locuteur 1:` ou `Locuteur 2:`. Deux voix préconstruites Gemini 3.8 contrastées (`voiceId` pour Locuteur 1, `secondaryVoiceId` pour Locuteur 2, `mode: "duo"`), `masteringProfile` à `podcast_close` (échange proche) ou `documentary_warm` (enquête, documentaire).

## Contrôle automatique (non bloquant)

Quand le texte contient les deux préfixes `Locuteur 1:` et `Locuteur 2:`, `editing-studio audio voice plan` ajoute des avertissements à `oralAudit.warnings` : tour de plus de 75 mots, tic béni-oui-oui, au moins 5 tours consécutifs d'écart de longueur inférieur ou égal à 5 mots, déséquilibre au-delà de 85/15. Ces avertissements ne bloquent pas la génération et ne modifient pas le score : ils demandent une relecture humaine du texte avant l'audition.

## Procédure

1. Lire l'archétype de la chaîne et choisir l'architecture.
2. Écrire le Hook Duo, lancer `voice plan`, corriger chaque avertissement.
3. Écrire le reste du script, puis relancer `voice plan`.
4. Déclarer les `timingCues` dans shot-list.v1 pour les répliques clés.
5. Générer une audition courte avec deux voix contrastées; valider à l'écoute avant `purpose: "full_narration"`.

Consulter aussi `gemini_tts_voice` pour le choix des voix et `human_voice_direction` pour le registre.
