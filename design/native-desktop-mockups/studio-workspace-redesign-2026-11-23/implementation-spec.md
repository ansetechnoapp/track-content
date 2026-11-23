# Spécification d’implémentation — Studio

## But et parcours

Le montage doit permettre de choisir une vue depuis n’importe quelle autre, savoir quel projet et quel état est ouvert, effectuer la prochaine action et vérifier son résultat sans perdre le contexte de composition. Le parcours principal est **Montage vidéo → sélectionner/importer un média → placer et éditer le clip → contrôler le lecteur et la timeline → corriger une source manquante ou revoir le rendu**. La récupération d’un média absent utilise l’action existante **Choisir un autre fichier…**; aucune fonction nouvelle n’est nécessaire.

## Système visuel

Viewport de référence : **1280 × 820 pixels de capture diagnostique**, pour le binaire Windows `gui-diagnostics`; l’échelle physique exacte Windows n’est pas consignée par le manifeste. Les images compactes à **980 × 680** servent de diagnostic supplémentaire, sans qualifier une fenêtre réellement redimensionnée, le dock ouvert ou une transition DPI.

- Fond fenêtre `#111315`; barre/app chrome `#191c20`; panneaux `#1b1e22`; surface surélevée `#23272c`; séparateurs `#363c43`.
- Texte `#e5e9ed`, aide `#a0a9b2`, information désactivée `#737d86`; accent cyan `#08c2cd`, sélection `#14393d`.
- Statuts gardent leurs teintes sémantiques : vert discret, avertissement ambre, erreur rouge. Une sélection n’utilise pas la couleur d’erreur.
- Rôles proposés : titre de vue 17 px, titre de panneau 13 px, corps 10–12 px, métadonnées 9–10 px. Les mockups utilisent Segoe UI; confirmer la police réellement chargée par egui avant de figer les tailles. Les unités d’implémentation sont des points egui, jamais déduits directement des pixels PNG.
- Espacements en pas de 4/8/12/16; zones de commande au moins aussi larges que les cibles de 28 px observées dans la timeline actuelle. Les poignées des panneaux restent identifiables.
- Les icônes des maquettes sont dessinées en vecteurs Pillow pour éviter les glyphes manquants; leurs implémentations doivent utiliser les icônes/peintures existantes et conserver noms accessibles, focus et info-bulles.

## Contrat commun

La barre native garde **Fichier**, **Modifier**, **Affichage**, **Aide**, le titre de projet, l’état **Copilote**, la sauvegarde et **Exporter la timeline** (désactivé si le code désactive l’export). La liste **Projets** est repliable; son contenu reste accessible. **Nouveau projet / montage**, **Bibliothèque** et **Scripts agents** restent à portée. Le rail affiche, dans l’ordre du code : **Montage vidéo**, **Timeline**, **Texte**, **Audio**, **Visuels**, **Rythme**, **Frame sélectionnée**, **Lecteur vidéo**.

Le shell conserve le `projectId`, la sélection, la tête de lecture, la timeline active et l’état de sauvegarde actuels. Chaque destination possède désormais un titre de page stable sous la barre native commune. Le changement de vue appelle les mêmes commandes/actions. Aucun renommage de route, état, commande ou champ métier n’est proposé. Une nouvelle animation, un raccourci clavier ou une action globale ne font pas partie de cette proposition.

## Vue, prochain geste et correspondance

| Vue et source principale | Travail suivant et résultat attendu | Contrôles/états conservés dans la maquette |
|---|---|---|
| **Montage vidéo** — `editing_studio_editor_ui.rs` → `composition_editor_ui(..., false)`; `editing_studio_composition_ui.rs` | Trouver/importer une source puis éditer le clip sélectionné. L’aperçu suit la composition; la timeline reste éditable. Si le média est absent, le réassocier ou le retirer. | Onglets **Séquences, Médias, Texte, Skills, Effects, Quiz, Template, Bibliothèque**; sources **Pixabay, Pexels, B-roll, Images**; **Rechercher**, **+ Importer**; carte avec **FICHIER INTROUVABLE**, **Choisir un autre fichier…**, **Retirer du montage**; aperçu **Préparation…**; Inspecteur Texte (texte, début, durée, taille, couleur, alignement, position); timeline + outils, pistes, clips et état enregistré. |
| **Timeline** — même éditeur avec `expanded_timeline=true` | Ajuster des clips et des pistes avec plus de place pour la chronologie, tout en gardant Médias, aperçu et inspecteur. | **Médias de la composition**, **Importer**, **Vectoriser (SVG)**, **+ Importer**; erreur fichier absent; aperçu, Inspecteur du texte, timeline à cinq pistes, verrou/visibilité/audio. |
| **Texte** — `text_audio_workbench_ui` | Modifier le script et les repères, puis rejoindre un timecode et contrôler les clips texte/voix synchronisés. | Onglets **Script, Skills, Bibliothèque**; état de synchronisation; texte du fixture; **Revue des repères temporels** et sélection ambre; aperçu; Inspecteur **Système créatif**, **Actualiser les partitions**, profils **Léger, Équilibré, Cinématique** et sept groupes repliables; timeline. L’import de légendes CapCut reste dans le panneau **Texte**; cette maquette montre l’état **Script**. |
| **Audio** — `audio_workbench_ui` et `editing_studio_audio_ui/` | Trouver/écouter une source et suivre les niveaux du bus audio pendant le mixage. | **Sources, Audacity, Repères, Skills, Bibliothèque, Voix**; **Rendus de production**, **Actualiser**, recherche, **Tri : Nom**, filtres **Tout, Voix, Musique, Effets** et compteurs; sources et écoute; **Console & Mesures (Bus Audio)**, Voix/Musique/Effets/Master, modes **YouTube -14, Podcast -16, EBU R128 -23**, mesures; timeline. |
| **Visuels** — `script_visuals_ui` | Comparer une proposition avec son passage et, si retenue, la placer sur la timeline; sinon ajouter une référence ou un média local. | Onglets **Visuels, Script & Passages**; galerie, filtres, recherche; **Glisser un fichier**, URL, **Ajouter la référence**; fiche locale indiquée **Fixture synthétique**; **Placer sur la timeline**, statut de plan, **Réserver**, passage lié; aperçu et timeline. La fiche illustrative vient du fixture, pas d’un contenu de production. |
| **Rythme** — panneau `editing_studio_rhythm_ui` dans Composition | Choisir **Habillage B-roll**, **Teaser / Récapitulatif** ou **Séquenceur d’images**; configurer, vérifier l’aperçu et la timeline. | Texte d’explication B-roll, **Configurer l’habillage B-roll**, aperçu, **Partager cette sélection**, Inspecteur Texte, commandes **A/B** et **Sélection de passages** réservées à Rythme, timeline. Chaque onglet garde son écran/action existant. |
| **Frame sélectionnée** — `frame_review_layout`, `editing_studio_design_ui.rs` | Consulter les frames de la planche ou les captures projet; corriger, refaire ou écrire une remarque ciblée. | **Planche de conception (12 frames)**, **Captures vidéo du projet**, règle **12 frames**, état réel du fixture **0 frames / préparation / aucune image**, **Commentaires**, **Corriger, Refaire, Remarque**, **Texte, Point, Zone**, brouillon local, **Publier**. Aucun asset n’est ajouté pour combler le vide. |
| **Lecteur vidéo** — `video_review_layout`, `editing_studio_render_ui.rs` | Lire le rendu courant, ouvrir un commentaire lié à une image, filtrer ou demander des corrections. | Statut d’indexation, contrôles de lecture/image/timecode, volume, Son/Cadre/zoom, saisie **Aller**, raccourci **C**, filtres **Tous, À corriger, En cours, À vérifier, Résolus**, commentaire, **Ajouter un commentaire · C**, demande groupée et **Demander les corrections**. Le motif coloré est le signal de test synthétique, non un rendu utilisateur. |

## Responsivité, clavier et mouvement

Le rail et les zones restent séparés; à largeur plus faible, la liste de projets demeure repliable et les panneaux se réorganisent depuis `ui.available_width()`/la hauteur utile. Comme `available_width` exclut la sidebar persistante, l’éditeur Composition garde ses trois panneaux jusqu’à 980 points de largeur utile; le sélecteur compact prend ensuite le relais. Dans Montage vidéo, la timeline occupe environ 42 % de la hauteur utile et respecte le minimum nécessaire aux pistes visibles. Frame empile l’aperçu et la planche; les commentaires sont accessibles en faisant défiler la zone. Visuels passe sa barre d’outils sur deux rangées; l’étiquette des filtres et le début du timecode sont coupés dans le framebuffer 980 × 680 et devront être vérifiés sur fenêtre Desktop.

Les mockups sont statiques : aucun changement de focus, ouverture/fermeture ou timing d’animation n’est promis. Les contrôles clavier et pointeur, l’ordre Tab, l’arbre d’accessibilité, les overlays, le dock ouvert et les transitions entre moniteurs restent à observer sur une fenêtre native.

## Acceptation

1. Chaque vue garde le même propriétaire fonctionnel et chaque contrôle rendu continue d’appeler le gestionnaire existant.
2. La capture 1280 × 820 garde les huit destinations et le contenu clé ci-dessus sans clipping des boutons, labels ou noms.
3. Aucun média manquant ne devient une vignette fictive; erreurs, `Préparation…`, file de production vide, zéro frame et commentaire restent fidèles à l’état.
4. La sélection et la tête de lecture restent partagées; la timeline garde ses pistes, outils et états actuels.
5. Les captures compactes restent diagnostiques : les filtres et le timecode de Visuels sont serrés; les captures ne valident ni le clavier/focus, l’interaction réelle et WebView2/lecture.
