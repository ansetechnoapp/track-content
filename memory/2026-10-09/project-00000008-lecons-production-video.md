# Leçons de production vidéo — exercice 00000008

## Pourquoi cette note existe

L’utilisateur a évalué la première version à 5/20 et a précisé que le projet est un exercice : les prochains agents devront pouvoir concevoir seuls une vidéo de qualité professionnelle, y compris quand aucune vidéo de référence n’existe. Cette note transforme les erreurs et les constats de l’exercice en méthode de production réutilisable. Les règles permanentes sont dans `memory/agents/03-video-capcut-medias.md`; cette note garde les faits et l’exemple daté.

## État constaté à la pause

- Le dernier aperçu est `project/00000008/production/canvas-webcodecs/renders/b8fd25b6-f157-40b8-8710-3831fdea0ac9-preview.mp4`, 1280 × 720, 30 i/s, 1 732 images, 57,733 s, H.264 High, BT.709 limité. SHA-256 : `9351a8b71aa49229de4b36b4c72bdfd142bc6ec1c5c156920affd5c718a41064`.
- Rapport du rendu : `C:/Users/kevin/.track-content/TrackContent/Desktop/artifacts/canvas-webcodecs/c665cc65f2735d4cc0d2ed0a/b8fd25b6-f157-40b8-8710-3831fdea0ac9-preview.json`. Composition SHA-256 : `93c1855a0ca849fe57d5a79d281719f65c746b22407de0f4ff3221ba241c3b0b`.
- La vidéo reste un aperçu non validé. Il n’y a eu ni lecture intégrale muette, ni écoute de la source ou de la sortie, ni import de cette version dans CapCut.
- La dernière correction fait revenir le volume 3D à la mascotte pixel vers 44,1 s. Sept comparaisons ciblées montrent que le fantôme à 44,5 s a disparu, mais que le carré orange y est trop petit. À 42,90 s, la sortie commence déjà à afficher une forme 3D translucide alors que la source montre encore la mascotte pixel. La silhouette et la rotation 3D restent éloignées.
- Les preuves b8fd sont les images `v9-mascot-42_90.png`, `43_20`, `43_60`, `44_00`, `44_10`, `44_30` et `44_50` dans `project/00000008/production/canvas-webcodecs/review-evidence/2026-10-09/`. Ce sont sept recherches temporelles ciblées, pas une comparaison dense ni une validation complète.

## Erreurs de méthode observées

1. **L’analyse de la source a pris le dessus sur l’analyse de la sortie.** L’utilisateur a relevé une grande différence de qualité alors que le premier rendu était complet. L’agent ne doit pas investir tout le budget d’observation dans la référence; chaque rendu doit recevoir une inspection de densité comparable.
2. **Une cadence d’une image par seconde ne règle pas le mouvement.** Elle convient à l’inventaire général et au rythme d’ensemble, pas aux raccords ou aux morphings. L’échantillonnage plus serré a montré que la séquence finale n’était pas celle supposée : la source revient au pixel vers 44,1 s. Après cette correction, les sept repères du nouveau rendu ont encore montré une entrée 3D trop précoce à 42,9 s. Contrôler le début, le corps et la fin d’une transition, pas seulement une frame autour de son centre.
3. **Un correctif local n’est pas automatiquement une transition réglée.** Le retour au pixel et la suppression du fantôme ont amélioré le raccord 44,1–44,5 s, mais ne valident ni la forme 3D, ni sa rotation, ni la transition précédente. Après chaque correction, examiner également le plan entrant et le plan sortant, ainsi que les holds concernés.
4. **Le code n’est pas la preuve du résultat.** Une composition déclarée animée peut produire un rendu figé, dédoublé, mal placé ou trop petit. Seul le média rendu permet de vérifier ce qui sera vu. Une copie identique de l’AAC prouve le remuxage, pas le calage ni la qualité d’écoute.
5. **Les modifications larges non relues sont risquées.** Un remplacement de texte avait rendu `FONT` autoréférent et bloqué le module au démarrage. Préférer une édition localisée, relire le diff et contrôler les références de constantes avant un rendu coûteux.
6. **Une correction de fin doit aussi mettre à jour l’état consigné.** Après plusieurs itérations, `quality-review.md`, `plan.md` et `Info.md` pointaient toujours vers un ancien aperçu. Toujours inscrire immédiatement l’identifiant, le chemin, le hash, les constats réellement vérifiés et les contrôles non faits; marquer les anciens rapports comme historiques plutôt que les laisser paraître courants.

## Résolution appliquée dans la reprise

- Le téléphone et la fenêtre ont été animés comme un même objet qui change de forme; d’autres transitions et détails ont été recalés par comparaison visuelle au fil des aperçus.
- La correction la plus récente a fait revenir la mascotte 3D au pixel vers 44,1 s et raccourci sa disparition avant le carré orange. Elle résout le fantôme observé à 44,5 s, mais ne corrige pas l’entrée 3D trop précoce vers 42,9 s ni les écarts de forme et de taille.
- Le dernier aperçu et les constats sont désormais inscrits dans `plan.md`, `Info.md`, `quality-review.md`, `memory/index.md` et ce compte rendu; l’avis utilisateur reste uniquement dans `users.md`.

## Méthode rapide pour les futurs projets sans référence vidéo

1. **Réduire l’incertitude du brief.** Écrire le public, la promesse, le contexte de diffusion, le ton, la durée, les faits indispensables et l’action attendue. Distinguer faits, hypothèses et questions qui changeraient réellement la production.
2. **Faire une recherche web avec une question précise.** Pour les faits et l’apparence d’un produit, consulter d’abord ses sources officielles. Pour la forme, comparer quelques travaux de bonne qualité et noter ce qui les rend lisibles ou mémorables (rythme, hiérarchie, contraste, typographie, transitions, son), puis synthétiser une direction originale. Pour un outil, vérifier sa documentation actuelle avant de bâtir le flux. Garder les URL directes, la date et la décision nourrie par chaque source. La recherche de références et de faits est distincte de l’acquisition de médias, qui reste soumise aux chemins autorisés du projet.
3. **Écrire une direction visuelle avant les scènes.** Résumer la promesse visuelle, les règles de composition, la palette, les caractères, la lumière, les matériaux et le vocabulaire de mouvement. Construire un storyboard/animatic avec le rythme et les intentions sonores; nommer pour chaque plan son point d’attention, sa fonction et son raccord.
4. **Choisir la matière et l’outil plan par plan.** Ne pas supposer que toute vidéo doit être générée, ni que toute vidéo doit être dessinée en code. Démonstration réelle, médias, images originales animées, illustration, animation codée, formes CapCut et approche hybride répondent à des besoins différents. Une image fixe générée n’est pas une séquence animée; les douze repères de Google Flow ne s’appliquent qu’au flux image-vers-vidéo concerné.
5. **Prototyper d’abord le risque créatif principal.** Tester un personnage, un morphing, une interface, un mouvement de caméra ou un traitement de matière avant d’appliquer la solution à tout le film. Si le prototype échoue, changer de méthode tôt au lieu de polir des scènes construites sur une mauvaise hypothèse.
6. **Travailler en passes et grouper les changements.** Verrouiller d’abord le récit et la durée, ensuite le blocking et les transitions, puis les détails de finition, puis le rendu et le son. Regrouper les corrections liées avant un rendu complet; extraire des images ciblées du rendu le plus récent pour l’inspection locale. Ne jamais utiliser la preuve d’un ancien rendu pour prétendre avoir vérifié une zone modifiée.
7. **Contrôler la sortie contre ses critères.** Avec une référence, comparer les mêmes frames, échantillonner assez dense pour mesurer le mouvement et consigner les écarts. Sans référence, comparer au brief, à l’animatic, aux faits, à la direction graphique, à la hiérarchie d’attention et au rythme sonore. Dans les deux cas, vérifier les détails en grand, les maintiens, la vidéo complète muette puis avec son, et réviser les affirmations à partir des preuves obtenues.

## Règles de gain de temps à retenir

- Réutiliser le CLI et le moteur canoniques du projet après vérification de leurs capacités; créer un nouveau CLI seulement si le besoin est récurrent et réutilisable.
- Employer la revue à 1 i/s pour comprendre la structure, puis passer à 10 i/s ou davantage aux transitions rapides. Ne pas coder un timing précis à partir d’une image approximative.
- Construire un échantillon visuel et un animatic avant toute réalisation longue; résoudre le risque principal avant de dupliquer son traitement.
- Regrouper les changements, vérifier les imports et constantes qui les affectent, produire un aperçu actuel, puis créer des planches ciblées. Une planche accélère le diagnostic, elle ne remplace pas la lecture intégrale.
- Garder le statut « aperçu non validé » tant que l’image, les maintiens et le son n’ont pas été contrôlés; l’achèvement technique d’un export n’est pas l’achèvement éditorial.

## Vérifications et état documentaire

- Sept captures appariées par temps de la zone 42,90–44,50 s ont été inspectées; aucune passe dense complète propre à b8fd n’a été faite.
- Les fiches `quality-review.md`, `plan.md` et `Info.md` ont été mises à jour pour identifier b8fd et décrire ses écarts. `users.md` n’a pas été modifié.
- Le pré-audit du registre a signalé que son lecteur ne reconnaît pas les champs `title` et `projectId` dans le format présent de `Info.md`, et que l’inventaire CapCut était indisponible. Aucune identité n’a été modifiée; cet audit n’a pas servi à valider une nouvelle liaison.
- Le compte rendu antérieur [`project-00000008-canvas-recreation.md`](project-00000008-canvas-recreation.md) est conservé comme historique; il ne décrit pas la version arrêtée à b8fd.
