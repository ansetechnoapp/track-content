# Finalité de Texte & audio : motion design typographique — 4 novembre 2026

## Correction de cadrage

L’utilisateur précise que la finalité principale de **Texte & audio** est l’animation et la présentation des textes à l’écran, dans une logique de motion design adaptée à chaque vidéo. Le sous-titrage et la voix ne définissent pas l’atelier; script, passages, minutage et son peuvent servir de matière et de repères à la création visuelle.

La règle permanente est inscrite dans [11-motion-design](../agents/11-motion-design.md#finalité-de-latelier-texte--audio).

## Cause de la confusion et état de l’exercice

La première démonstration a créé quatre passages de script et des minutages estimés de mots, sans clip texte visible, animation ou élément audio. Elle ne pouvait donc pas produire de différence à l’image. L’explication qui a suivi a mis trop de poids sur les sous-titres et la voix.

Sur la copie d’exercice Mirinda `291fb57d-c21c-4a9b-ae44-f6f64382107d`, une incrustation graphique statique « La mousse orange déborde » a ensuite été créée pour 20–27 s et rendue dans un aperçu PixiJS de sept secondes. La frame à 23 s a été examinée et confirme que le texte apparaît lisiblement sur la bouteille. Cette incrustation prouve qu’un clip texte change l’image; comme elle est statique, elle ne démontre toujours pas le cœur animé indiqué par l’utilisateur. La composition Mirinda d’origine n’a pas été modifiée. Aucun audio n’a été ajouté et les minutages de script restent estimés.

Le code actuel de Texte & audio expose des clips texte et leurs traitements, des décorations, des animations avec les recettes `fade`, `slide`, `group_reveal`, `word_reveal`, `word_emphasis` et `frame_reveal`, ainsi qu’un aperçu rendu. Le guide du parcours se trouve dans [`agent-first-cli.md`, Atelier Texte & audio](../../native/track-content-desktop/docs/agent-first-cli.md#atelier-texte--audio). La présence d’un script ou de timings ne crée donc pas automatiquement un texte visible ou animé.

## Recherche sur les workflows Claude Opus 5.5

Les exemples publics consultés montrent deux parcours utiles : des vidéos de motion design créées en code puis rendues en MP4, et des montages de prises réelles enrichis par la typographie animée, la mise en page et des sons synchronisés. Un créateur décrit l’envoi de sa vidéo brute et d’un brief, puis un travail sur les coupes, la typographie, les légendes, la disposition et le mix sonore; un autre donne un brief de 15 secondes pour un showreel de motion design. Un exemple avancé décrit un moteur visuel, une prévisualisation scrubbable, le calage sur les mots et les beats, puis un rendu déterministe.

Ces publications sont des comptes rendus de créateurs, pas une garantie de résultat automatique. Elles montrent Claude comme directeur/créateur de code dans un pipeline de rendu ou de montage; le MP4 dépend des outils qui exécutent le code ou manipulent la vidéo.

- [Adrian Duta — animation typographique et montage d’une prise réelle](https://createmotion.io/motions/x-2109187815195992248/)
- [Simple Motion Graphics with Opus 5.5 — brief de 15 secondes](https://www.reddit.com/r/ClaudeAI/comments/1wrl488/simple_motion_graphics_with_opus_55/)
- [Workflow Opus 5.5 avec beats, timing des mots, preview et rendu](https://www.reddit.com/r/ClaudeCode/comments/1x5i0zv/found_an_ai_song_decided_to_make_an_ai_video_for/)
- [Collection de cas et chaînes de rendu déclarées](https://github.com/apimodels/claude-opus-5-5-video-prompts)
- [Annonce officielle Claude Opus 5.5](https://www.anthropic.com/claude-opus-5-5)

## Prévention

Pour une future explication ou démonstration, commencer par le message visuel à faire comprendre, observer le plan et choisir une hiérarchie typographique et un mouvement liés à son action. Créer un vrai clip graphique animé, rendre quelques secondes, puis examiner le résultat à vitesse réelle. La voix, les sous-titres, la musique et les effets ne sont ajoutés que s’ils servent cette intention. Ne pas présenter des passages à temps estimé ou un texte statique comme une démonstration complète du but de l’atelier.

Le parcours concret quand l’agent reçoit seulement de l’audio, de la vidéo ou du texte est maintenant consigné comme règle permanente dans [11 — Motion design](../agents/11-motion-design.md#rôle-opérationnel-selon-les-entrées-disponibles). Il commence par vérifier les ressources déjà présentes, classe le rôle du texte, puis produit un vrai texte graphique animé ou indique précisément l’entrée manquante.

## Complément du 4 novembre — durée audio/vidéo de la copie d’exercice

Après l’ajout de l’audio par l’utilisateur, la copie `Exercice Texte et audio - Mirinda` a été recalée à la durée complète de la voix : 80,256 s, de 0 à 80,256 s pour les deux pistes. La vidéo reprend les 11 segments de la version découpée documentée pour CapCut, à 1,7847×; le son source vidéo reste muet. « ÇA MONTE » est placé au début du panache Mirinda et « DÉBORDE » au début du débordement. La composition de production d’origine est intacte.

Le contrôle de structure a signalé zéro erreur et 46 avertissements liés aux anciens minutages estimés et aux anciens liens de passages. L’aperçu CLI n’a pas pu être lancé : le statut conservait une session Desktop périmée dont le processus n’était plus actif. Le texte du script de l’atelier reste à rapprocher de l’audio avant tout calage verbal des animations; le rendu final n’a pas été revu visuellement dans cette passe. La vitesse 1,7847× reste donc un choix technique non jugé artistiquement; ce n’est pas une méthode par défaut pour tout écart de durée.

## Vérification effectuée

- Sources locales lues : `memory/agents/11-motion-design.md`, `native/track-content-desktop/docs/agent-first-cli.md` et `native/track-content-desktop/src/editing_studio/text_audio.rs`.
- Aperçu réel de sept secondes produit pour la révision 6 de la copie d’exercice; la frame à 23 s examinée montre le texte graphique.
- Aucun test logiciel exécuté; aucune animation texte ni piste audio n’a encore été ajoutée à l’exercice.

## Démonstration de motion design du 4 novembre — révision 17

Cette mise à jour corrige l’état décrit juste au-dessus, qui était exact avant la démonstration de motion design. La composition d’exercice `291fb57d-c21c-4a9b-ae44-f6f64382107d` contient maintenant une séquence réellement animée sur les images Mirinda : « ÇA » entre en premier, « MONTE » surgit depuis le bas avec un overshoot et se maintient pendant la montée du panache, puis « DÉBORDE » arrive depuis la droite avec une emphase. `MONTE` reste 4,8 s; le style orange et les placements de part et d’autre de la bouteille sont conservés. La composition d’origine n’a pas été modifiée.

L’aperçu réel de la révision 17 couvre 59,0–70,2 s : 11,2 s, 336 images, 30 i/s, H.264; run `1681e62b-cf57-4a7d-8eb2-32ef9025c458`. La séquence et les images ciblées sont dans le dossier `previews` de cette composition, sans publication dans la bibliothèque Rendus. Les images examinées à 60,48, 60,9, 61,2, 64,8, 66,3, 66,6, 67,1 et 69,6 s confirment les entrées décalées, le maintien, la sortie puis l’arrivée de « DÉBORDE » sur l’action; le texte reste en dehors de la bouteille et de son étiquette. Ce contrôle porte sur cet extrait, pas sur le film entier.

Le contrôle structurel donne 0 erreur et 46 avertissements, déjà présents pour les minutages de script estimés et les anciens liens de passage déplacés; aucun nouveau type de diagnostic n’a été ajouté. La mesure sonore du seul extrait est au plancher du rapport (`-70 LUFS`, sans true peak); cela ne décrit pas le mix complet et l’écoute du passage reste à faire.

## Revue critique après recherche et retour de l’utilisateur — 4 novembre

L’utilisateur rappelle que l’objet de **Texte & audio** est de créer et présenter des textes animés comme du motion design : typographie cinétique, cadres/cartes avec texte, listes et étapes, traitements 2D ou 3D et autres styles adaptés au film. La section ne doit pas devenir un atelier centré sur les sous-titres et la voix. Cette clarification est maintenant inscrite dans [11 — Motion design](../agents/11-motion-design.md#finalité-de-latelier-texte--audio), avec un critère séparé pour les démonstrations de capacités.

### Ce que montre réellement notre révision 17

J’ai revu les images de l’aperçu `1681e62b-cf57-4a7d-8eb2-32ef9025c458` (`frame-001`, `frame-004`, `frame-009`, `frame-014`). Elles montrent le plan Mirinda comme élément dominant, puis trois libellés simples — « ÇA », « MONTE », « DÉBORDE » — posés successivement de chaque côté de la bouteille. La couleur orange et les entrées décalées créent un lien temporel avec l’action, mais la réalisation garde une seule police sans système typographique visible, une seule idée de composition et des mouvements élémentaires de déplacement/échelle. Elle ne présente ni cadre ou carte conçus comme composition, ni liste animée, ni transformation des lettres, ni séquence de styles 2D/3D. La grille de pictogrammes déjà présente dans l’image n’est pas une liste graphique réalisée dans l’atelier.

La revue précédente de la révision 17 a donc confondu « le texte apparaît au bon moment » avec « l’atelier est bien démontré ». La vidéo sert surtout de fond et le texte agit comme une ponctuation proche d’un titre/sous-titre. C’est un petit test de placement et de keyframes, pas une démonstration satisfaisante de l’étendue ou du niveau visuel attendu. L’évaluation favorable formulée avant ce retour était trop généreuse; elle est corrigée ici.

### Recherche et références comparées

J’ai échantillonné plusieurs clips accessibles publiquement. Les archives qui hébergent les exemples se déclarent indépendantes; les attributions à un modèle viennent des créateurs et ne sont pas une vérification indépendante du pipeline. Prudence sur les métadonnées : ces pages étiquettent deux clips « Claude Fable 5.5 », tandis que la liste officielle Anthropic consultée indique **Fable 5.1**, pas Fable 5.5. Ces clips restent donc des références visuelles; ne pas s’en servir comme preuve d’une capacité d’Opus 5.5 ni d’une version Fable confirmée. [Liste officielle des modèles Anthropic](https://platform.claude.com/docs/en/models/overview).

- **Opus 5.5 — « Showreel opens on a bold Decision title card »** : le clip observé part d’un grand mot noir, orange et blanc répété sur une trame; les plans suivants passent à des formes volumétriques brillantes. Le changement de hiérarchie et de matière porte la séquence; ce n’est pas seulement un libellé entrant sur un plan. [Vidéo et attribution du créateur](https://claudevideo.org/videos/showreel-opens-on-a-bold-decision-title-card).
- **Opus 5.5 — « Laws of motion… »** : les échantillons visibles montrent « Inertia » en grande typographie sur une grille en perspective, une sphère, un repère circulaire et une flèche; un autre temps montre une phrase extrudée en gros caractères noirs. Le texte explique le mouvement physique et adopte une échelle/profondeur appropriée. [Vidéo et notes d’archive](https://claudevideo.org/videos/laws-of-motion-told-with-3d-type-cubes-and-a-newtons-cradle).
- **Opus 5.5 — « One shape morphs through a dozen UI states »** : des échantillons par intervalles d’environ une seconde montrent la même forme évoluer entre bouton, lecteur, curseur, bascule, onglets/graphique et palette de commande/notification. Le prompt publié par le créateur demande une réaction à chaque battement, les clics du curseur et un retour à la forme initiale pour boucler. [Étude de cas et prompt](https://github.com/apimodels/claude-opus-5-5-video-prompts/blob/main/cases/motion-graphics/03-one-shape-morphs-through-a-dozen-ui-states-on-the-beat.md).
- **Archive étiquetée « Claude Fable 5.5 » — « Coral starburst… »** : l’étoile orange se recompose en éléments d’interface encadrés et en vues de liste/tableau, avec un curseur qui effectue l’action. C’est une référence visuelle de carte/interface et de présentation en liste; l’étiquette modèle/version est à traiter avec la réserve ci-dessus. [Vidéo et notes d’archive](https://claudevideo.org/videos/coral-starburst-morphs-into-a-task-list-and-a-cursor).
- **Archive étiquetée « Claude Fable 5.5 » — « Seven-step kinetic explainer… »** : les captures montrent un diagramme de réseau, un titre fort et un indicateur de progression d’étapes; le mouvement graphique organise l’explication. L’étiquette modèle/version est à traiter avec la réserve ci-dessus. [Vidéo et notes d’archive](https://claudevideo.org/videos/seven-step-kinetic-explainer-of-how-a-language-model-is).
- Une publication créditée à **Opus 5.5** propose par ailleurs une progression « toggle → typographie → graphe → morphing de formes → texte cinétique → trame → carte de fin », un motif orange récurrent et une boucle où le dernier cadre revient au premier. La page expose le brief du créateur, mais son lecteur n’a pas pu être lu dans le navigateur; garder ces éléments comme intention de prompt, pas comme observation directe du clip. [Publication et prompt du créateur](https://createmotion.io/motions/x-2107121188027707651/).

Les docs Anthropic décrivent Opus 5.5 comme un modèle à entrées texte/image et sortie texte. La conclusion opérationnelle est que l’agent écrit ou orchestre une composition animée; un navigateur ou moteur de rendu transforme ce code en images et MP4. Les vidéos « faites avec Opus » ne sont pas des vidéos générées directement par le modèle. [Documentation officielle des modèles](https://platform.claude.com/docs/en/models/overview) · [Workflow de rendu décrit par l’archive indépendante](https://claudevideo.org/how-it-works).

### Prévention

Quand l’utilisateur demande de démontrer l’atelier, faire des compositions typographiques le sujet de la courte étude et montrer plusieurs familles, avec un fil directeur : par exemple mot 2D qui se recompose, carte/cadre, liste à entrées successives, puis une utilisation de profondeur ou de 3D si elle sert l’idée. Une vidéo de production ordinaire peut en retenir seulement une ou deux. À chaque beat, juger la hiérarchie, la mise en page, la transformation, la lecture et la continuité à vitesse réelle. La présence de trois mots au bon timing ne valide ni le style, ni la variété, ni la qualité du motion design.

Le contrat de capacités et les recettes disponibles ne suffisent pas à prouver la qualité du résultat : seul le rendu effectivement observé peut le faire. La révision 17 reste en place comme exercice déjà montré; aucune modification de composition n’a été faite pendant cette recherche et critique.
