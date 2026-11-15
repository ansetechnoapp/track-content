# Méthode de traitement d’image pour les agents

## 1. Comprendre le projet avant de toucher aux pixels

Lire `Info.md`, `plan.md`, `Prompts.md` s’il existe, le storyboard courant et les images approuvées qui définissent la continuité. Noter dans le manifeste les documents réellement lus. Pour chaque image, expliquer :

- son rôle narratif et le beat qu’elle doit faire comprendre;
- le sujet ou détail vers lequel le regard doit aller;
- le rapport avec l’image précédente et la suivante;
- la palette, la matière et le contraste déjà approuvés;
- les éléments intouchables : identité du personnage, visage, texte, chiffres, logos, symboles et faits représentés.

Inspecter l’image elle-même, à sa définition native. Repérer les défauts de génération qui méritent une correction, les zones utiles au mouvement futur, les bords qui seront recadrés et les détails fragiles. Une retouche de couleur ne corrige pas un visage mal formé, une main impossible ou une erreur historique : ces défauts demandent une correction de la source ou une nouvelle génération.

## 2. Concevoir une intervention propre à chaque image

Choisir d’abord une image qui raconte quelque chose et qui mérite une intervention. Pour les captures d’interface, cartes, graphiques, infographies, schémas, documents, logos et textes, choisir `strategy: "preserve"` : la lisibilité et la fidélité priment sur la décoration.

Pour une illustration, un portrait, une photo ou un produit, écrire une phrase de direction qui relie **l’action du beat**, **le foyer** et **la sensation recherchée**. Ajouter au plus deux couches de lumière ou d’atmosphère autorisées par le manifeste. Régler position, direction, couleur et opacité depuis l’image observée. Les paramètres identiques ne doivent pas être recyclés d’une image à l’autre; l’outil rejette les interventions exactement répétées dans un même manifeste.

Exemples de décisions possibles, à réinterpréter selon la scène : une lumière chaude resserrée sur l’objet qui déclenche l’action; une brume froide qui recule vers l’arrière-plan; un assombrissement périphérique très léger qui isole une silhouette. Ce sont des primitives de compositing, pas des presets à appliquer automatiquement.

Les opacités sont plafonnées à 18 %. Réduire l’intensité ou renoncer si la couleur invente une information, transforme la matière, voile une expression, masque un détail utile, nuit à la lisibilité ou casse la continuité. Ne pas ajouter grain, netteté artificielle, netteté IA, aberration, poussière, feu, fumée ou texture sans justification et ressources dédiées.

Appliquer cette logique de décision avant de remplir les effets :

1. **Le sujet porte des données ou du texte?** Préserver la géométrie et le contraste; ne pas ajouter de couche décorative sur l’élément.
2. **La source a une erreur de génération visible** (anatomie, identité, objet, symbole ou fait)? Corriger la source dans un parcours adapté ou demander une nouvelle génération; une lumière colorée ne répare pas cette erreur.
3. **L’image est juste, mais le beat manque de point focal?** Une `focal-light` discrète peut attirer le regard vers un élément déjà présent.
4. **Le beat commence un déplacement ou oppose deux espaces?** Une `directional-wash` peut guider l’œil dans le sens observé; elle ne doit pas suggérer une porte, une source lumineuse ou un événement absent.
5. **Les bords concurrencent le sujet?** Une `edge-vignette` très légère n’est appropriée que si aucun détail narratif utile n’y est placé.
6. **La source fonctionne déjà et aucun choix ne l’améliore?** `preserve` est une décision complète; le lot n’a pas besoin d’effets pour chaque image.

Dans `visualFocus`, nommer un élément repéré dans l’image, pas seulement le thème du prompt. Dans `signature.rationale`, relier cet élément à la fonction du beat et préciser ce que l’intervention laisse intact. Chaque manifeste doit donc contenir des décisions motivées par les images réellement observées; copier une série de réglages dans tout le storyboard n’est pas une passe créative.

## 3. Rédiger et contrôler le manifeste

Le modèle exécutable est [`gimp-image-treatment-manifest.example.json`](../../../../tools/video-production/gimp-image-treatment-manifest.example.json). Le manifeste contient :

- les deux identifiants du projet, la direction artistique et les documents consultés;
- un chemin d’original relatif au dossier du projet et un identifiant stable par image;
- `storyFunction`, `visualFocus`, `protectedDetails` et un point focal normalisé de 0 à 1;
- `signature.name`, `signature.rationale`, `strategy` et les paramètres bornés des couches;
- les sources sous `medias/<folderId>/01_sources/images/`, désignées par leur chemin relatif à ce dossier;
- un nom de passe neuf pour les PNG/XCF sous `medias/<folderId>/02_generations/retouches_gimp/`;
- les rapports et l’instantané du manifeste dans `project/<folderId>/production/gimp-image-treatment/<passe>/`.

Ne mets jamais de texte Scheme, Python, shell, filtre libre ou chemin absolu dans le manifeste. Le runner n’accepte que trois types de couche (`focal-light`, `directional-wash`, `edge-vignette`) et traduit les paramètres en SVG qu’il ouvre comme couches dans GIMP. Le `.xcf` garde ces couches séparées et le `.png` sert aux opérations ultérieures. Les deux binaires restent dans le hub partagé; le rapport textuel reste sous `project/<folderId>/production/`.

Lance d’abord le préflight; il est en lecture seule. Il vérifie l’identité dans `Info.md`, la présence des documents, les types et dimensions des fichiers, les empreintes et la disponibilité de GIMP 3. Si le préflight échoue, corrige la cause avant de demander le traitement.

## 4. Appliquer dans GIMP et faire la revue visuelle

Lancer l’action protégée une seule fois pour le manifeste complet. Le runner garde les originaux intacts, traite jusqu’à 24 fichiers séquentiellement dans un seul GIMP headless, vérifie le code de sortie, les signatures XCF/PNG et les dimensions, puis produit un rapport avec les empreintes SHA-256. Les sorties sont nouvelles; l’outil refuse d’écraser un dossier existant.

Comparer source et PNG à taille native, puis comparer les images ensemble dans leur ordre narratif. Dans `review`, renseigner `reviewer` et `notes`, puis mettre à `true` les contrôles `nativeSize`, `protectedDetails`, `sequenceContinuity` et `signatureDistinct`. Passer `status` à `approved` seulement si les quatre contrôles sont vrais. Sinon garder `pending`, refaire le manifeste avec un nouveau dossier de sortie, puis relancer GIMP.

Le rapport n’est pas un avis esthétique. Il atteste aussi la provenance de la copie : source originale, même SHA-256 avant et après GIMP, version GIMP, XCF éditable, PNG vérifié et contrôle visuel. Une planche de contact ne peut être créée dans ImageMagick qu’à partir de ces PNG attestés; elle ne remplace pas la revue des images sources.

## Références techniques officielles

- Le [manuel GIMP sur les arguments de lancement](https://docs.gimp.org/3.0/en/gimp-fire-up.html) documente `--no-interface`, `--batch`, le choix d’interpréteur et `--quit`.
- Le guide développeur [Script-Fu Tools](https://developer.gimp.org/resource/script-fu/scriptfu-tools/) décrit le traitement par lots et l’évaluation d’un fichier Scheme avec `gimp-console`.
- Le [guide de migration du PDB version 3](https://developer.gimp.org/resource/script-fu/porting_scriptfu_scripts/) documente les chemins `GFile`, les vecteurs de calques et les erreurs de signature que le runner doit vérifier en sortie.
- L’API GIMP 3 documente le chargement d’un fichier comme calque via [`Gimp.file_load_layer`](https://developer.gimp.org/api/3.0/libgimp/func.file_load_layer.html), son insertion avec [`Image.insert_layer`](https://developer.gimp.org/api/3.0/libgimp/method.Image.insert_layer.html), le nommage des calques par [`Item.set_name`](https://developer.gimp.org/api/3.0/libgimp/method.Item.set_name.html) et la conversion d’une image en RGB avec [`Image.convert_rgb`](https://developer.gimp.org/api/3.0/libgimp/method.Image.convert_rgb.html). Le manuel précise que les appels batch doivent être suivis d’une vérification du code de sortie et des fichiers réellement créés.
- Le [rapport local du test GIMP headless](../../../../memory/2026-09-13/gimp-obs-headless-test.md) recommande Script-Fu sur cette machine historique, après des avertissements libpango/PyGObject au chargement de greffons Python.
