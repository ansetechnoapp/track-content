# Méthode de motion design commune aux agents

## Contexte

Le 12 octobre 2026, l'utilisateur demande que les agents du projet disposent d'instructions pour produire un motion design animé de qualité, indépendamment du modèle intervenant. Périmètre de cette intervention : consignes et skill local, sans création de vidéo ni modification de production.

## Symptôme observé

L'utilisateur signale une qualité insuffisante des productions des agents. La mémoire du 9 octobre rapporte déjà une première réalisation notée 5/20 et une inspection de sortie moins approfondie que celle de la référence. Cette intervention n'a pas revisionné ces médias : la note antérieure est une preuve de retour utilisateur et de méthode, pas un nouveau jugement visuel.

## Cause confirmée

- Le fichier 03 contient déjà des exigences de direction artistique, de prototypage et de finition; il serait faux de conclure qu'aucune consigne de qualité n'existait.
- Le skill d'entrée `.agents/skills/hyperframes/SKILL.md` recommandait encore HyperFrames pour de nouvelles compositions et des installations par `npx`, tandis que le fichier 08 désigne Canvas/WebCodecs comme moteur officiel et conserve HyperFrames pour l'historique.
- Les instructions locales ne disposaient pas d'une bibliothèque dédiée combinant décisions de mise en scène, partitions temporelles, exemples adaptés au contrat Canvas courant et diagnostics des défauts observables. Cela limite leur utilité pédagogique; ce constat n'établit pas à lui seul la cause de chaque mauvais rendu.

## Résolution

- Ajout de `memory/agents/11-motion-design.md`, routé depuis `AGENTS.md`, l'index thématique et le fichier 03, pour rendre la lecture du skill obligatoire à tout agent effectuant du motion design vidéo.
- Création de `.agents/skills/motion-design/SKILL.md` et de cinq références : direction artistique, chorégraphie, recettes de scènes, patterns Canvas et critique visuelle.
- Réécriture de l'entrée locale HyperFrames en routeur vers les autorités actuelles; références historiques conservées.
- Ajout de `CLAUDE.md` comme pointeur vers l'entrée canonique, sans copie des règles.
- Remplacement du chemin HyperFrames périmé dans l'inventaire de rendu du fichier 03 par des pointeurs vers le contrat et le guide exécutables.

## Prévention

L'autorité permanente de cette méthode est le fichier 11 et le skill vers lequel il route. Les exigences de finition restent dans 03, le moteur dans 08 et les commandes dans le guide vidéo. Les recettes donnent des exemples et des valeurs de départ, sans imposer un style universel ni convertir une autoévaluation en validation utilisateur.

## Validation

- Deux audits indépendants en lecture seule ont inspecté les consignes et le moteur; le premier lancement de l'audit moteur a échoué pour capacité du modèle, puis sa reprise a abouti. Aucun rendu n'a été lancé par ces audits.
- `quick_validate.py` réussit pour `motion-design` et pour l'entrée locale `hyperframes`.
- Contrôle de 11 documents : 66 liens locaux résolus, aucune marque de remplacement UTF-8 détectée.
- Deux blocs JavaScript de la référence Canvas chargés comme modules. Contrôles réussis : bornes des courbes, valeurs finies, dépassement séparé de l'alpha, frontières de phases, équilibre des groupes de contexte, indépendance de l'ordre d'appel des frames, échelle de preview et rejet d'un ratio incompatible. Le contexte d'épreuve est simulé; ce contrôle ne prouve pas les pixels ni la qualité artistique.
- Consultation effective du contrat `video.canvas-webcodecs-manifest-render` par `pnpm run agent:scripts -- show` : runner protégé, audio obligatoire, bail `heavy-render` et API cohérents avec les références écrites.
- `git diff --check` ciblé réussit. Les changements préexistants du dépôt ont été conservés.
- Relecture indépendante de la référence Canvas contre les sources du runner : aucune erreur factuelle ni API inventée signalée.
- Test indépendant du skill sur un brief documentaire de 8 secondes sans voix, comparaison fictive 10→6 minutes et carte devenant fenêtre. L'agent a produit une direction, 240 frames à 30 i/s, un calcul exact de baisse de durée, des blocs numériques stables, un raccord avec invariant et des contrôles ciblés. Il a signalé l'audio obligatoire, les polices non vérifiées et l'absence de preuve artistique; aucun manque créatif bloquant n'a été relevé. Ce résultat valide l'utilisabilité des instructions pour préparer un plan, pas la qualité d'une animation.

## Limites / risques

Aucune vidéo ni bande-son n'a été produite ou examinée pour valider artistiquement cette bibliothèque. Les exemples ne sont pas des livrables terminés. Les capacités décrites du runner sont datées et devront être confrontées au code lorsqu'il évoluera. Ces instructions rendent une méthode et des critères communs accessibles; elles ne garantissent pas le niveau d'un modèle particulier ni leur application effective par tous les agents.
