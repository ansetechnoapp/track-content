# Plan de production — dossier `00000009`

## Classification et profil de production

- **Statut au 18 octobre 2026 :** le master v3 a été encodé après validation de la planche révision 7, puis rejeté artistiquement par le retour utilisateur dans cette conversation. L’utilisateur juge seul le B-roll réussi; la composition et l’animation sont à reprendre. Les rendus v1/v2 restent historiques. Le canal reste à confirmer et le format 9:16 reste provisoire. Voir le [contrôle qualité courant](./production/quality-review.md#master-v3--retour-utilisateur-du-18-octobre-2026).
- **Type éditorial principal :** vidéo de motivation racontée autour d’un premier petit pas. « Récit fictif / conceptuel » est une piste de classification de travail; le type Studio reste « À préciser » tant qu’une valeur prise en charge n’est pas confirmée.
- **Approche de production :** création originale, sans vidéo de référence ni média déjà fourni.
- **Forme narrative :** narration en voix off, explicitement demandée; pas de présentateur prévu à ce stade.
- **Approche visuelle v1 :** graphisme animé original Canvas, avec beaucoup de texte et sans médias réels; l’utilisateur juge cette approche insuffisamment illustrative. Le retour est consigné dans [users.md](./users.md).
- **Approche visuelle v2 réalisée :** chaque passage est porté par une scène dessinée (personne, pièce, carnet, geste d’écriture, respiration, calendrier, seuil), le texte restant secondaire. Le mouvement continue tout au long du film. Aucun média stock n’a été récupéré; les illustrations dessinées ne sont pas qualifiées de médias réels.
- **Profil retenu :** récit court guidé par la voix, avec des scènes illustrées et des gestes concrets. Le master v1 Canvas 2D + WebCodecs reste historique; ne pas l’utiliser comme livrable v2.
- **Faits qui justifient ces choix :** durée demandée de 60 secondes, liberté de sujet et ordre imposé texte → audio → recherche de visuels dans `users.md`; priorité donnée au motion design continu.
- **Ressources présentes :** brief utilisateur; texte v2 raccourci approuvé; audio Vivienne v2 approuvé (59,64 s); illustrations Canvas v2; rendus historiques v1/v2; trois plans filmés Pexels appréciés dans le retour utilisateur; storyboard, composition et cinq PNG v3 dans le Studio; [MP4 v3 à retravailler](./production/canvas-webcodecs/renders/d071e4d3-cb83-4730-b6ed-e3256536373d-final.mp4).
- **Travail ouvert :** recomposer la progression visuelle avec la [partition de chorégraphie](../../.agents/skills/motion-design/references/choregraphie.md#2-organiser-les-beats) et le [contrat permanent](../../memory/agents/03-video-capcut-medias.md#animation-composée-seconde-par-seconde), puis préparer la nouvelle proposition par le parcours de revue existant; canal/destination et format restent à confirmer.
- **Décisions de mise en page :** destination de publication absente du brief. Le master et le brouillon CapCut sont en vertical 9:16, 1080 × 1920, 30 i/s; ce format est un choix provisoire de production et le canal n’est pas confirmé.

## Concept de travail — proposition

Une personne attend de se sentir prête devant une tâche trop grande. L’image ramène progressivement le problème à une seule action réalisable maintenant; ce premier geste déclenche un mouvement qui s’amplifie. La conclusion invite le spectateur à choisir son propre premier pas d’une minute. Ton direct et encourageant, sans culpabiliser ni promettre une transformation instantanée.

La métaphore peut partir d’un point ou d’un trait isolé qui devient un chemin rythmé. Palette, typographie, scènes et mouvements précis restent à concevoir après le script et le choix du format. Dans chaque plan, un seul élément domine l’attention à la fois; les autres couches restent discrètes et vivantes.

## Texte et voix — version v1 approuvée

- Script complet : [narration-v1.txt](./production/narration-v1.txt).
- Longueur : environ 136 mots, calibrés pour une minute avec des pauses brèves.
- Statut : texte approuvé explicitement par l’utilisateur; audio complet approuvé et enregistré dans le registre vocal.
- Audio : voix française Vivienne, 42,89 s; artefact `2e358b50-8e04-42aa-8a69-9c8f3063f74f`.
- Les repères automatiques couvrent 134 des 136 mots canoniques. Ils ont servi au placement des éléments graphiques; aucun SRT ni sous-titre n’a été fabriqué à partir de ce minutage partiel.
- Fin : l’audio approuvé reste intact; une conclusion visuelle animée prolonge le master jusqu’à 60 s, conformément au choix de l’utilisateur. Pas de musique ajoutée.

## Révision v2 — texte approuvé et rendu synchronisé

- Le constat utilisateur est confirmé : le flux MP4 v1 dure 60 s, mais la voix parlée ne dure que 42,89 s; la fin muette n’est pas une narration synchronisée sur une minute.
- Le texte v2 de 191 mots avait été approuvé, mais la prise Vivienne durait 61,92 s; elle est écartée. La version raccourcie retire « Une ligne suffit. Un pas aussi. » et compte 185 mots : [texte approuvé](./production/revision-v2/narration-v2-shortened-proposed.txt).
- L’audio complet Vivienne `f02c0065-d0b5-4509-9773-3eb316ad0f4f` a été approuvé dans la revue vocale. Il dure 59,64 s; le dernier repère vocal se termine à 59,376 s. Le service n’a fourni que 183 repères sur 185 mots : le SRT partiel ne sera pas utilisé comme sous-titres. Les cinq scènes sont calées sur les fins audibles des paragraphes.
- Le MP3 approuvé et son rapport sont conservés sous `production/revision-v2/`; le manifeste v2 pointe vers ce MP3. Le master final dure 60,000 s, avec seulement 0,36 s de queue après le MP3 source.
- Le storyboard illustré est réalisé : [storyboard v2](./production/revision-v2/storyboard-v2-proposed.md). Personnes, pièce, carnet, respiration, calendrier et marche portent les passages; le texte reste en appui.
- Master v2 : [MP4 final](./production/canvas-webcodecs/renders/8c267d0b-b3f5-4544-bfaa-f8d671604354-final.mp4). Il dure 60,000 s (1 800 images, 30 i/s); la piste AAC dure 60,000 s et le MP3 source approuvé 59,640 s. SHA-256 MP4 : `e6132c02e44e06226e8d50c4f5d35800835a853e153a30af87bcee84f6c2a919`.
- La [planche finale](./production/revision-v2-final-contact-sheet.jpg) a été examinée. FFprobe et le décodage complet FFmpeg confirment l’intégrité technique; les détails figurent dans [quality-review.md](./production/quality-review.md).
- Le précontrôle officiel des médias stock reste bloqué par l’absence de clé Pexels/Pixabay; aucune recherche ni aucun téléchargement réel n’a eu lieu. Le runtime Node embarqué est présent et `projects list` confirme désormais `synchronization.verified: true`. Les essais et leurs limites figurent dans le [compte rendu du 12 octobre 2026](../../memory/2026-10-12/broll-preflight-and-capcut-registry-repair.md). Les visuels dessinés ne sont pas présentés comme des photos ou vidéos.

## Étapes

- [x] 1. Écrire la narration originale v1 avant toute recherche visuelle; texte transmis pour confirmation.
- [x] 2. Générer la voix complète après l’approbation du texte; audio approuvé par l’utilisateur.
- [x] 3. Après le texte et l’audio, retenir des visuels graphiques originaux faute de connecteur média disponible; aucun média externe à attribuer.
- [x] 4. Découper la narration en scènes et concevoir mouvements, raccords et porteurs d’attention; canevas 9:16 provisoire.
- [x] 5. Construire et rendre le motion design v1, puis importer ce master historique dans une nouvelle piste du brouillon CapCut lié.
- [x] 6. Contrôler la durée de conteneur de la v1; ce contrôle était insuffisant, car la durée parlée n’a pas été comparée à la durée vidéo. Le retour utilisateur a révélé le défaut; voir [quality-review.md](./production/quality-review.md).
- [x] 7. Faire approuver le texte v2 de 191 mots et mesurer la narration : le MP3 fait 61,92 s et la parole va jusqu’à 61,619 s; cette prise est trop longue pour la cible.
- [x] 8. Faire approuver le texte raccourci, générer l’audio complet Vivienne, vérifier sa durée et obtenir l’approbation de l’utilisateur.
- [x] 9. Créer des illustrations originales pour chaque passage après le précontrôle Sites bloqué; elles ne sont pas présentées comme des médias réels.
- [x] 10. Rendre le MP4 v2 et contrôler ses dimensions, codecs, cadence, durées, SHA-256, décodage intégral et échantillons visuels. Le master Canvas/WebCodecs est le fichier vidéo livré; l’export natif CapCut reste indisponible.

## Progression et décisions ouvertes

- Initialisation du dossier, de la liaison Studio/CapCut et de la projection Desktop : terminée et auditée le 9 octobre 2026.
- Texte v1 et audio source approuvés; master MP4 v1 de 60 s et clip CapCut conservés historiquement. Le retour utilisateur a depuis rejeté ce résultat comme livrable : la parole est de 42,89 s et les visuels sont trop textuels.
- Révision v2 rendue et contrôlée; le texte raccourci de 185 mots et l’audio Vivienne de 59,64 s ont été approuvés. La narration se termine à 59,376 s; les scènes sont recalées sur les cinq fins de paragraphe.
- Le moteur générique Canvas 2D + WebCodecs a produit et décodé la composition propre au projet. Les caractéristiques, empreinte, revue visuelle, état CapCut et limites de validation sont dans [quality-review.md](./production/quality-review.md).
- Révision v3 en préparation : trois fichiers verticaux de cottonbro studio, Pexels, ont été récupérés depuis des URLs publiques observées dans les pages sources. Leur licence, titres, attribution, pages, durées, dimensions, reçus et empreintes sont contrôlés dans [le manifeste](./production/revision-v3/media-acquisition.json) et [le rapport média](./production/revision-v3/review/report.json). [Le storyboard](./production/revision-v3/storyboard.md) suit les quatre repères de paragraphe approuvés; [la composition](./production/revision-v3/composition-v3.mjs) et [son manifeste](./production/revision-v3/render-manifest.json) réutilisent le MP3 Vivienne v2 approuvé.
- Préparation et dépôt v3 du 13 octobre : cinq PNG de conception et les trois sources filmées sont dans le Studio; les masters v1/v2 restent disponibles en bibliothèque. Le [reçu de dépôt](./production/revision-v3/studio-review.json.studio-receipt.json) et [le contrôle live](./production/revision-v3/review/studio-live-verification.json) identifient ces révisions. Le 18 octobre, l’API a confirmé la validation humaine courante de la planche révision 7 avant l’encodage de la v3.
- Retour du 18 octobre après livraison du MP4 v3 : B-roll jugé réussi, animation composée jugée insuffisante. La revue antérieure a confondu mouvement du média et progression de la mise en scène; les échantillons et mesures techniques ne valident pas la qualité artistique. Le [rapport courant](./production/quality-review.md#master-v3--retour-utilisateur-du-18-octobre-2026) consigne le fichier exact et la reprise nécessaire. Les consignes communes et le skill ont été corrigés; aucune nouvelle animation n’a été produite pendant cette correction des instructions.
- Le SRT est absent volontairement puisque les repères disponibles ne couvrent pas tous les mots; aucune musique n’a été ajoutée. Les trois plans Pexels de la v3 sont consignés dans le manifeste d’acquisition.
- Format provisoire : vertical 9:16; destination/canal non confirmé. Le master MP4 local est livré comme sortie Canvas/WebCodecs, pas comme export natif CapCut.
- Réparation du registre le 2026-10-12 : titre CapCut réaligné par la commande contrôlée `project:capcut-title`, avec sauvegarde et conservation des identifiants; audit final « synchronisé », projection Desktop vérifiée. Aucun contenu de timeline n’a été modifié.
- Lire les retours dans [users.md](./users.md) avant chaque nouvelle passe.

## Refonte v4 — 18 octobre 2026

Composition et partition de 60 secondes préparées; 12 images déposées au Studio (révision 20). Nouvelle validation humaine requise avant MP4. Voir [la revue v4](./production/revision-v4/review/observations.md) et [le storyboard](./production/revision-v4/storyboard.md). La v3 reste rejetée; la v4 est une proposition en revue.

- Suite v4 : planche 20 validée par l’utilisateur; aperçu et master de 60 s encodés. Master : production/canvas-webcodecs/renders/7eb3358a-8979-47b1-90d8-09704f5fd1bb-final.mp4. Voir la revue v4 pour les contrôles et la limite d’écoute.
