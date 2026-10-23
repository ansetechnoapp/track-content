# Animation composée — retour sur le projet 00000009

## Faits observés

- Le 18 octobre 2026, l’utilisateur rejette la qualité artistique de la vidéo `Une minute pour commencer` après le master v3. Il juge seule l’acquisition autonome des B-rolls réussie et demande une animation conçue seconde par seconde, avec un choix inventif de texte, illustrations, images, B-rolls, animation 2D/3D et autres techniques, transitions et son.
- Le fichier concerné est `project/00000009/production/canvas-webcodecs/renders/d071e4d3-cb83-4730-b6ed-e3256536373d-final.mp4`, SHA-256 `8842583eb8bc728f3583a78846f4e6502de52278eb186c6b85e10bb945d07990`. Son encodage et ses mesures techniques avaient réussi; cela ne prouvait pas sa qualité artistique.
- La revue précédente s’appuyait sur des images échantillonnées et des mesures. La lecture intégrale à vitesse réelle et l’écoute subjective n’avaient pas été effectuées.

## Cause confirmée

- La consigne 03 assimilait un zoom infime, une dérive ou du grain animé à une preuve suffisante de vie d’un plan. Sa passe de maintien demandait seulement de pouvoir nommer un élément mobile.
- La composition v3 ne construit qu’un titre par segment, effacé après environ 5,5 secondes, au-dessus des plans filmés et d’un compteur. L’agent a confondu mouvement de la source et animation conçue pour faire progresser le récit.
- La formulation sur un porteur unique a aussi été trop restrictive : plusieurs éléments coordonnés peuvent former un foyer dominant. Une ancienne phrase permettait au son de prendre le relais de l’image, ce qui contredisait la demande d’animation visuelle permanente.

## Résolution et prévention

- L’autorité permanente est désormais [03 — Animation composée seconde par seconde](../agents/03-video-capcut-medias.md#animation-composée-seconde-par-seconde). Les index de racine et thématique, le fichier 11 et l’entrée du skill y renvoient.
- La [méthode de chorégraphie](../../.agents/skills/motion-design/references/choregraphie.md#2-organiser-les-beats) décrit la partition temporelle à construire dans le storyboard existant. La référence Critique visuelle traite le diagnostic « B-roll réussi, composition pauvre » et les preuves nécessaires.
- Le [plan du projet](../../project/00000009/plan.md) et son [rapport qualité](../../project/00000009/production/quality-review.md) portent le rejet courant. Le fichier `users.md`, propriété de l’utilisateur, a été conservé tel quel.
- Les commentaires techniques de l’ancien rendu restent historiques. Aucun nouveau rendu ni génération de média n’est déclenché par cette correction des instructions.

## Vérification de cette intervention

- Audit initial du registre canonique réussi : 10 dossiers, identités synchronisées.
- Relecture ciblée des consignes et de la composition v3; audit indépendant en lecture seule ayant confirmé la faiblesse de l’ancien critère.
- `quick_validate.py` réussit pour le skill motion-design; contrôle de 10 documents et de leurs 109 liens locaux réussi, ancres incluses. `git diff --check` ciblé ne signale aucune erreur.
- Relecture indépendante des diffs : aucun défaut actionnable signalé sur la fidélité à la demande, les couches coordonnées, les responsabilités des documents et les limites de validation.
- Exercice indépendant en lecture seule sur un brief fictif de 8 secondes : le skill produit huit tranches avec sélection d’un objet illustré, construction de son trajet, déplacement, contact et résolution typographique au-dessus du B-roll. Les matières, poses, raccords et limites sonores sont explicités. Cet exercice vérifie l’utilisabilité de la méthode; aucun média n’a été produit ou visionné et aucune qualité artistique nouvelle n’est revendiquée.

## Reprise concrète v4

Projet 00000009 : refonte Canvas déterministe, 60 actions timecodées, 12 scènes, 12 PNG publiés au Studio révision 20. Ancienne validation révision 7 invalidée; à cette étape, une nouvelle validation utilisateur restait requise avant le MP4. Revue : project/00000009/production/revision-v4/review/observations.md. Les titres des scènes natives sont immuables : conserver les identités existantes et expliciter les nouveaux titres dans la direction visuelle. La surface Outils web doit rester active pendant les calculs WebView2. users.md inchangé.

Suite : l’utilisateur a validé la planche 20. Aperçu puis master v4 encodés; fichier final 7eb3358a-8979-47b1-90d8-09704f5fd1bb-final.mp4 (SHA 7fac034cdb249d822000593a18e2a13e72d4ed957798f86e212d445040513d08), contrôles techniques et 60 images inspectées; écoute intégrale non attestée.

## Ce que la refonte v4 a changé dans la méthode

Le retour a isolé précisément une réussite (les B-rolls) et un défaut (le reste paraissait peu animé), puis demandé une progression composée tout au long de chaque seconde, par plusieurs matières reliées à la voix. Pour comprendre le besoin, conserver les B-rolls et la narration approuvés; traduire la critique en critère vérifiable — chaque seconde ajoute une action visuelle utile, liée au sens et au son — au lieu d’ajouter un effet uniforme ou de recopier simplement la liste des techniques proposées.

La v4 a utilisé les repères de la narration pour organiser 60 actions dans 12 scènes, avec des transformations, dessins, typographie, formes et raccords variés autour des mêmes sources filmées. La revue de planche a fait corriger la superposition de « RÉSULTAT » et « RESPIRE » et clarifier l’avant/après avant rendu. Après validation, l’encodage final a été publié dans la bibliothèque; l’agent a sélectionné le nouveau rendu et laissé le Studio sur le Lecteur vidéo. Ces étapes forment désormais la méthode transférable, détaillée dans [les consignes vidéo](../../agents/03-video-capcut-medias.md#comprendre-les-retours-et-les-transformer-en-mise-en-scène) et le [skill motion-design](../../.agents/skills/motion-design/SKILL.md).
