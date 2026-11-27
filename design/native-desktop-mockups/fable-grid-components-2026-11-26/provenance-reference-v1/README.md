# Source et planche dans la fiche Template — proposition v1

## Tâche

Depuis **Montage vidéo → Template**, retrouver l’origine d’une référence sans confondre la vidéo analysée avec le pêle-mêle stocké pour le template. Le résultat doit montrer séparément la page de découverte, la publication d’origine, l’URL du MP4, le statut des droits et le stockage de la planche.

## Baseline observée

- Capture de référence : [`template-reviewed/editing-studio-montage-video.png`](../captures/template-reviewed/editing-studio-montage-video.png), 1920 × 1080 pixels. Le harnais demandait un viewport de 1920 × 1080 points, mais n’a pas enregistré `pixels_per_point`; les dimensions logiques effectives restent donc inconnues.
- Capture diagnostique synthétique du build `db8568d3a54e95a289b0cf94fe292eeb387d67849944b3fd0482c84860d6b5fb`, fixture sans média ni brouillon réel, état `Référence visuelle` ouvert. Ce n’est pas la fenêtre Desktop de l’utilisateur.
- Le code correspondant affichait le skill lié, le pêle-mêle, la vignette `00:13.400`, puis le host de la planche avec **Ouvrir** et **Copier**. Il ne séparait pas les métadonnées de la vidéo d’origine de celles de la planche.
- Cette capture prouve l’état du build de base uniquement. Elle ne prouve pas la nouvelle proposition ni l’interaction des contrôles.

## Maquette et comportement proposé

![Fiche Template avec la provenance vidéo séparée du stockage de la planche](template-reference-panel.png)

SHA-256 de cette maquette synthétique après révision des libellés : `1f9f0f683fbcde737cd0a0e5f9ef205e29d87341b828f8be038ebb49402a8939`.

- Garder le skill relié et le panneau repliable existants.
- Ajouter le bloc **VIDÉO SOURCE** : créateur et plateforme s’ils sont connus, durée, empreinte/poids du MP4 analysé, statut des droits, puis des menus **Fiche de découverte**, **Publication originale** et **Vidéo source** quand leurs URL existent. Chaque menu contient **Ouvrir** et **Copier le lien**.
- Afficher **Droits non vérifiés · référence visuelle uniquement**. Cette valeur décrit les informations actuellement enregistrées; elle ne constitue pas une conclusion juridique.
- Conserver le pêle-mêle et sa vignette de `00:13.400` comme éléments d’analyse. Afficher leur hash, leur taille locale et **ImageKit** dans un groupe distinct, avec accès **Ouvrir la planche** / **Copier le lien**.
- Utiliser les couleurs et les composants egui existants : fond `PANEL` (27, 30, 34), surface `PANEL_RAISED` (35, 39, 44), texte `TEXT` (229, 233, 237), aide `TEXT_MUTED` (160, 169, 178), accent cyan `ACCENT` (8, 194, 205), statut non vérifié `WARNING` (212, 165, 80). Aucun nouveau token visuel n’est proposé.
- L’inspecteur possède déjà une zone de défilement vertical. La proposition réserve une seule rangée de liens; les labels restent nommés, sans action cachée au survol.

## Données affichées dans ce pilote

- Créateur : `@iamwesleysmits`; plateforme de publication : X.
- Page de découverte Skillry et publication X enregistrées dans une fiche commune versionnée `fable-5-2-iamwesleysmits.v1`.
- Le MP4 fourni par l’utilisateur reste référencé sur `media.skillry.dev`. Il n’est pas téléversé dans le hub des templates.
- Le pêle-mêle local fait 65 406 octets et son SHA-256 est `cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337`; une URL ImageKit est déjà enregistrée. Cette URL héberge la planche, pas le MP4.
- Les fiches créées par le factory enregistrent une empreinte et un poids local du MP4 analysé. La fiche pilote historique ne possède pas encore ces deux champs; le panneau les affiche seulement lorsqu’ils existent. Dans les deux cas, le MP4 ne devient pas un média du template et n’est pas téléversé au CDN.
- Skillry crédite le créateur et relie sa publication, mais la page ne déclare pas de licence de réutilisation. Le statut reste donc `unverified`.

## Revue de la maquette

- La hiérarchie répond à la question de stockage : **VIDÉO SOURCE** et **PÊLE-MÊLE DE LA SOURCE** ont des titres distincts, et seul le second porte l’adresse ImageKit.
- Le bloc de provenance ajoute de l’information, mais le panneau reste dense. La zone de défilement préexistante est le propriétaire du débordement; il faudra confirmer le dernier bouton dans une capture post-build.
- La maquette est une composition déterministe réalisée à partir de la capture synthétique, pas une capture du code modifié. Elle est montrée à 1920 × 1080. Aucun parcours compact, état clavier/focus, clic ou DPI n’a été validé.

## Séquence de travail

Le premier patch de présentation avait commencé avant la lecture complète du skill UI, qui demande une maquette revue avant les changements d’interface. Les modifications UI ont été suspendues; cette maquette et sa revue précèdent la reprise de l’implémentation. Le manifeste et le résolveur de provenance sont des changements de données et de CLI, distincts du dessin du panneau.

## État de l’implémentation

- La fiche source est versionnée sous `templates-hub/references/`. La factory la crée à partir du SHA-256, réutilise les mêmes métadonnées et ajoute une nouvelle version si elles changent; elle ne publie pas le MP4.
- Les liens de découverte, publication, MP4, créateur et plateforme sont facultatifs. Les droits restent `unverified` par défaut. Le manifeste pointe vers la fiche et le `template show` renvoie `reference_source` séparément de la planche `board`.
- La sélection **Stockage en ligne du pêle-mêle** envoie uniquement le WebP sur le pool configuré. La vérification de statut du 26 novembre confirme trois comptes configurés, un WebP sur ImageKit (65 406 octets), zéro sur Publitio et zéro sur Cloudinary. Cette vérification n’a rien envoyé.
- La factory n’indexe pas elle-même le catalogue. `editing-studio template index` demeure une étape explicite.

## Vérification restante

Une première capture post-build a été produite dans `../captures/provenance-postbuild/` sur fixture isolée (`fixtureRevisionUnchanged: true`). Elle révèle un chevauchement des détails de la planche et un bouton écrasé : le code de disposition a été réorganisé verticalement après cette capture. Le build qui l’a produite a réussi avec trois avertissements `dead_code`.

Le build intégré suivant a réussi. La [capture après correction](../captures/typography-corrected/editing-studio-montage-video.png) montre les liens source et la planche sans chevauchement dans le viewport large; les commandes de la planche sont plus bas dans le défilement et n’ont pas été actionnées. La fixture indique `fixtureRevisionUnchanged: true`. La CLI du même build renvoie `reference_source.status: loaded` et `linked_skill_verification.status: verified` pour la brique et le playbook. Aucune interaction, capture compacte ou preuve d’export n’est associée à cette capture.

1. Capturer de nouveau le panneau du binaire intégré, puis comparer les labels, la densité, le reflow, le clipping et le défilement à la maquette.
2. Vérifier à l’exécution le digest/version du skill nouvellement épinglé et les cas d’écart.
