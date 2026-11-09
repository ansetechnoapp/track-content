# Spécification — Effects dans Montage vidéo

## Parcours principal

Depuis **Studio de montage → Montage vidéo**, sélectionner un clip vidéo ou image dans la timeline. Ouvrir **Effects** dans le panneau Médias, repérer l’effet voulu et cliquer **+ Ajouter**. Le rendu apparaît dans le lecteur partagé. Le clip conserve sa durée et sa place; l’effet reste dans sa pile. Sélectionner le clip montre les réglages, l’activation et la suppression dans l’Inspecteur.

## Pourquoi ce panneau existe

Effects sert à traiter l’image d’un plan directement dans le montage : par exemple enlever la couleur, donner une teinte sépia ou adoucir l’image avec un flou. Le but est de choisir un effet dans une bibliothèque, de voir le montage courant dans le lecteur et de régler le résultat sur le clip sélectionné. Cette action porte sur une vidéo ou une image de la timeline; elle ne transforme pas une proposition de texte animée en aperçu temporaire.

Une carte déjà présente dans la pile indique **Ajouté** et ne peut pas être ajoutée une seconde fois depuis le catalogue. L’utilisateur peut supprimer puis réajouter cet effet. Le catalogue n’a pas de lecteur temporaire ni d’action « prévisualiser/appliquer » : c’est le lecteur commun qui montre le montage courant.

## Placement et hiérarchie

- **Effects** est un onglet du panneau gauche de **Montage vidéo**, à côté de **Séquences**, **Médias** et **Bibliothèque**. Il ne s’affiche pas dans **Texte & audio** ni dans **Timeline**. Cette correction remplace la décision antérieure qui gardait le mauvais panneau d’animations de texte sous le nom Effects dans Texte & audio.
- Dans **Texte & audio**, garder **SCRIPT SOURCE**, **Skills** et **Bibliothèque**. Le catalogue Skills reste destiné aux consignes Markdown/JSON à transmettre à l’agent.
- Le panneau Effects présente une recherche, des catégories et des fiches compactes. La première ligne donne le clip sélectionné et sa plage; elle empêche d’appliquer un effet au mauvais objet.
- L’Inspecteur garde les bornes et transformations du clip. La nouvelle section **EFFETS APPLIQUÉS** affiche chaque effet dans l’ordre, avec activation, intensité et suppression.
- La timeline garde une seule plage par clip. Un petit badge d’effet peut signaler le clip; aucun calque d’effet temporaire n’est créé. La bibliothèque suit le modèle initial de filtres non destructifs attachés aux clips. Les transitions ciblant une coupe et les calques d’effet partagés seront des outils distincts si on les ajoute ensuite.

## Première bibliothèque implémentée

Trois filtres statiques, non destructifs, appliqués à un clip vidéo ou image : **Noir et blanc**, **Sépia**, **Flou gaussien**. Chaque effet possède une intensité de 0 à 100 % et un état activé/désactivé. Les valeurs sont conservées par clip dans la composition et rendues par Pixi/WebGL et HyperFrames. Les montants sont statiques pour la durée du clip; les images clés de paramètres ne sont pas incluses dans cette tranche. Les **85 %** affichés dans le mockup sont une valeur synthétique d’exemple sur un effet déjà ajouté, pas le réglage initial d’un nouvel effet.

Les transitions entre deux plans, les effets de piste/plage partagée et les clips de réglage ne font pas partie de cette tranche. DaVinci Resolve traite les transitions sur une coupe et propose aussi les clips de réglage pour plusieurs plans; leur ajout nécessiterait un modèle temporel dédié. Le premier modèle reste donc par clip.

## États à conserver

- Aucun montage actif : message d’état existant.
- Aucun clip vidéo/image sélectionné : le catalogue explique qu’il faut sélectionner un clip; les actions **+ Ajouter** sont désactivées.
- Clip sélectionné sur une piste verrouillée : l’effet peut être consulté; l’ajout, l’activation, l’intensité et la suppression sont désactivés.
- Effet déjà dans la pile : **Ajouté** est visible, et les paramètres se gèrent dans l’Inspecteur.
- Erreur d’enregistrement : garder le message d’erreur du flux de montage et ne pas masquer la sélection.

## Éléments graphiques et données

La maquette réutilise les fonds, textes, séparateurs, accent cyan, rayons et dimensions des panneaux observés dans le build live. Les zones de contenu reprennent la capture réelle `f0f6c65e99d2298c437fb707ceab4baa2536dfa662fb02659994003958d820c1.png`.

Le panneau gauche, le lecteur, l’Inspecteur et le clip de timeline sélectionné sont des états proposés. L’image de laboratoire est une illustration vectorielle synthétique produite par le générateur de maquette; elle ne provient pas du montage live ni de CapCut. Le mockup n’est pas une capture de l’implémentation.

## Adaptation et limites

En vue large, les quatre destinations du panneau gauche (**Séquences**, **Médias**, **Effects**, **Bibliothèque**) partagent la rangée existante en utilisant sa largeur disponible; aucun défilement horizontal n’est ajouté. En vue compacte de **Montage vidéo**, ajouter **Effects** au sélecteur de panneaux déjà utilisé pour **Médias / Aperçu / Inspecteur**. **Bibliothèque** reste le contrôle séparé existant. La vue compacte suit le seuil egui déjà en place (`available_width() < 920.0`), pas une largeur CSS ou physique inventée. Le lecteur conserve son ratio; l’Inspecteur conserve son défilement vertical existant. Les bornes, la vitesse, l’opacité, les transformations et les commandes de revue des pauses restent accessibles dans les sections actuelles de l’Inspecteur; la section Effects s’ajoute sans les remplacer.

La maquette montre seulement le cas large 1920 × 1028. La capture de l’implémentation est disponible en [large](./postbuild/diagnostic-wide-final-2/editing-studio-montage-video.png) et en [vue compacte](./postbuild/diagnostic-compact-final-2/editing-studio-montage-video.png). Le framebuffer diagnostic laisse le lecteur noir malgré une source synthétique valide; la revue confirme le placement et les commandes de l’effet, mais pas les pixels filtrés dans le lecteur. La build diagnostique compile; aucune suite de tests n’a été lancée.
