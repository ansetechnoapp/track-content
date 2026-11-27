# Skill Fable Kinetic Tech (fable-kinetic-tech)

## Rôle

Ce skill guide l’agent dans l’usage des scènes Fable déjà présentes dans Track Content. Le playbook fable-5-2-reel-playbook est la source de vérité pour l’ordre, les versions et les durées de ce pilote.

## Pilote, sept scènes en vingt-huit secondes

Le pilote dure 28 secondes, avec sept scènes consécutives de 4 secondes. La référence observée dure 47,55 secondes. Le pilote condense son arc. [Référence de Wesley Smits](https://skillry.dev/ai-videos/fable5-2/iamwesleysmits-599912)

1. fable-hook-split — poser la question et la promesse.
2. fable-html-window-card — transformer l’accroche en invite visible dans une fenêtre native. Le mot héro amorce le passage vers la preuve CSS.
3. fable-css-wave-card — faire progresser la grille 7×7 en vague, puis poser « keyframes. for fun. ».
4. fable-backend-pipeline — relier le résultat à son architecture backend et à une métrique.
5. fable-parallel-agents — rendre le travail simultané lisible par les barres.
6. fable-mascot-waveform — humaniser le rythme et porter une punchline courte.
7. fable-stacked-outro — conclure avec la signature.

Le playbook référence chaque scène par son identifiant et sa version. Pour inspecter les repères et les paramètres du montage, utiliser `editing-studio template show fable-5-2-reel-playbook`. Le préfixe des paramètres correspond au numéro de scène.

## Charger le skill et la référence avant d’appliquer une scène

Avant de choisir ou d’appliquer une scène, l’agent appelle `editing-studio template show <template-id>`. Il lit `linked_skill.markdown` et `linked_skill.rules`, inspecte `reference_source.record` séparément de `board`, puis examine `board.local_path` ou une URL de `board.urls` au timecode de `board_focus`. Pour un montage multi-scène, il inspecte le playbook puis chaque scène qu’il compte appliquer. `template apply` modifie la composition mais ne charge pas le skill; ne pas confondre appliquer le manifeste et lire ses consignes. Si le skill, la fiche source ou la planche est indisponible, signaler cette limite et ne pas prétendre avoir comparé la scène à sa source.

La fiche source indique la page de découverte, la publication originale, le MP4 utilisé pour l’analyse, son créateur, sa durée et le statut de droits enregistré. Un statut `unverified` limite la vidéo à l’analyse visuelle de la référence; l’agent n’ajoute pas son MP4 ni des extraits de celui-ci au montage produit. La planche ImageKit est un dérivé distinct, adressé par son empreinte SHA-256.

Ces références servent à apprendre le rythme, le système visuel et les relations entre composants. Elles ne remplacent pas le brief du projet; l’agent adapte les principes au nouveau contenu et ne colle jamais la vidéo originale comme arrière-plan.

Dans fable-html-window-card, construire la fenêtre avec un cadre natif et ses trois points VectorRig. L’invite (prompt) et le mot héro (heroWord) sont deux TextClip séparés, liés à leurs paramètres et animés dans cet ordre. Ne pas réintroduire HtmlWidget. L’aperçu natif doit rendre les mêmes éléments que le rendu.

Dans fable-css-wave-card, conserver le fond, le cadre et la grille comme trois GraphicClips. Le cadre VectorRig porte ses trois points et ses séparateurs. Le kicker, le titre, le nom de fichier, le mot-clé lime, le reste du code blanc et la signature basse sont six TextClips distincts. Le mot-clé et le reste du code restent adjacents, sans cartouche superposé; la signature arrive après 700 ms. La scène autonome dure 1,6 s par défaut (96 images à 60 i/s), d’après le passage observé avant la carte backend. Garder la grille en mouvement pendant toute la scène : ne pas régler `settle_start`, `settle_end` ou `settle_fill`, car ils produisent une pose fixe et effacent les reprises d’onde visibles dans la référence. `wave_speed` et la phase sont des approximations paramétrables; le CSS original n’est pas disponible. Ne fusionner aucun de ces textes dans un clip graphique.

## Contrat des composants

Une couche purement visuelle (fond, cadre, grille, diagramme, barres, waveform, rig ou séparateur) est un GraphicClip; un TextClip vide n’est jamais un substitut à un GraphicClip. Si une même couche contient un dessin et une inscription, séparer le dessin et le texte en clips natifs distincts, les nommer par leur type et les animer sur les mêmes repères quand ils doivent rester synchronisés. Le texte visible dans un pêle-mêle ou un VectorRig ne compte pas comme texte éditable : créer un TextClip explicite pour ce libellé.

- La vidéo source et son pêle-mêle sont des références visuelles. Ne jamais mettre la vidéo source sous les calques du template pour simuler sa réalisation.
- Chaque texte visible doit être un TextClip natif, modifiable dans l’inspecteur et relié à un paramètre quand le template le réutilise. Le nom d’un composant graphique reste une étiquette, pas du texte caché.
- Un cadre, une grille, une fenêtre ou une forme animée est un GraphicClip natif avec son propre calque. Garder le fond, les formes et les textes séparés afin que l’agent puisse les isoler, déplacer, masquer ou remplacer dans la timeline.
- Réutiliser le pêle-mêle par empreinte SHA-256 et enregistrer ses liens CDN dans le manifeste. Une scène ne doit pas embarquer une copie de l’image ni une copie de toute la vidéo.
- Utiliser ImageClip, VideoClip et AudioClip pour les médias réels quand ils font partie du résultat. Distinguer l’A-roll de la voix ou du B-roll selon leur rôle, et les nommer clairement.
- VectorRig et le widget HTML/CSS sont les composants code disponibles pour cette scène. GSAP et Three.js ne sont pas encore des types natifs de composant du Studio : ne pas les représenter par un clip texte; il faudra leur ajouter un contrat de rendu et un type de clip dédié avant de les déclarer disponibles.

## Direction et rythme

- Donner à chaque scène une idée visuelle nette et une hiérarchie Kicker → titre → légende d’appui.
- Les scènes durent 4 secondes. Un changement visuel interne toutes les 1,8 à 3 secondes évite un plan sans évolution.
- Garder les accroches courtes (7 mots maximum), un contraste lisible et des entrées décalées de 90 à 140 ms. Pour les accélérations, utiliser la courbe cubic-bezier [0.16, 1.0, 0.3, 1.0] et limiter le dépassement à 1,04.
- Adapter chaque composition aux formats 9 × 16 et 16 × 9 avec les styles propres au ratio, des marges de sécurité de 8 % et autoShrinkMinPx pour les textes exposés.
- Tous les textes modifiables restent liés à un parameterKey ou à un token de paramètre. Les quatre rôles visibles dans la fenêtre native (kicker, titre, prompt, heroWord) sont permis sur cette scène. Garder au plus deux phrases complètes simultanément.

## Assemblage et son

Réutiliser les scènes dans l’ordre du playbook. Chaque scène garde ses paramètres et sa version, et les raccords doivent prolonger l’idée précédente. Un whoosh court convient à une coupe franche. Un pop ou un tick signale une carte ou une progression. Réserver l’impact grave à la signature avec un bref silence d’appui. Ces cues restent des options de mixage, pas une obligation d’ajouter du son à chaque événement.

Pour adapter ce rythme au gaming, à la finance, au sport ou à la cuisine, modifier les couleurs et les libellés nécessaires sans transposer les métaphores techniques hors contexte.

## À vérifier

- Ne pas faire concourir deux accents de mouvement pour le regard.
- Ne pas afficher plus de deux phrases complètes en même temps.
- Ne pas placer du texte clair sans fond sur une zone lumineuse.
- Garder les changements de direction rapides. Les longues transitions adoucies cassent le tempo de ce pilote.
