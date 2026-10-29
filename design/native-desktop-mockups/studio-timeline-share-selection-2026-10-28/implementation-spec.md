# Spécification d’implémentation

## Tâche et déclencheur

Dans Studio de montage > Timeline, activer **Sélection de passages** pour composer un lot de cibles destinées au bouton de partage déjà prévu dans l’Inspecteur. L’utilisateur peut combiner des plages et des clips entiers avant de partager une seule fois.

## Composition et libellés

- Ajouter le bouton bascule **Sélection de passages** à la barre d’outils de timeline, dans l’espace disponible après les outils existants.
- Lorsque le mode est actif, afficher la bande **À partager** entre la barre d’outils et la règle. Chaque cible apparaît comme une puce avec une lettre, son type, ses bornes ou son nom de clip, sa portée de pistes lorsque c’est une plage, et un bouton `×`.
- Donner les lettres dans l’ordre d’ajout : `A`…`Z`, puis `AA`, `AB`… Après retrait, renuméroter les cibles visibles selon leur ordre courant.
- Aligner les bornes de plage sur les images de la composition et les afficher en secondes à trois décimales. Une plage couvre l’intervalle semi-ouvert `[début, fin)`; un glissement dans une seule image sélectionne cette image.
- Afficher **Tout effacer** à droite de la bande; le désactiver quand elle est vide. Dans l’état vide, afficher « Glisse sur la timeline pour ajouter un passage · clique un clip pour l’ajouter entier ».
- Peindre les plages avec un fond turquoise transparent, un contour et leur lettre. Souligner un clip cible entier avec un contour et sa lettre. Utiliser les jetons de thème existants; le sens reste compréhensible sans s’appuyer uniquement sur la couleur.
- Garder « À partager » et « Tout effacer » visibles pendant le défilement horizontal des puces. Sous 560 points disponibles, raccourcir l’aide vide; les commandes et les puces restent sur une seule rangée dans la vue compacte.

## Gestes et états

- Mode inactif : garder exactement les clics, déplacements, rognages, liaison, lecture et sélection du clip actuels.
- Mode actif : glisser dans la zone temporelle de la règle ou des pistes pour créer une plage. Le temps est quantifié à la cadence de la composition. Quand la durée du montage s’arrête au milieu de la dernière image rendue, la borne de fin exclusive suit la frontière d’image suivante; elle peut donc dépasser la durée de moins d’une image.
- Dans ce mode, un glissement commencé au-dessus d’un clip reste un glissement temporel et ne déplace ni ne rogne le clip. Un clic sans glissement ajoute le clip entier; cliquer une seconde fois sur ce clip retire cette cible.
- Ne pas changer la sélection du clip de l’Inspecteur, le curseur de lecture, le modèle de composition, son historique d’annulation ou son état de sauvegarde à la suite d’une sélection de partage.
- Une plage inclut toutes les pistes par défaut. Son menu **Pistes** permet d’inclure une sélection non vide de pistes ou de revenir à **Toutes**. Chaque plage garde son filtre propre. Conserver séparément les plages qui se chevauchent et les clips entiers.
- Quitter le mode masque sa bande et ses surbrillances, tout en conservant la liste durant la session. Un changement de projet, de composition ou une modification du montage vide la liste, conserve le mode courant et affiche la raison dans la bande quand elle est visible.
- Sans composition active, le basculeur et les gestes de partage sont désactivés; les gestes d’édition existants restent actifs.

## Données transmises

- Stocker le mode, le brouillon de plage et les cibles dans l’état de session de l’éditeur, distinct de `selected_clip_id`.
- Exposer un instantané immuable avec `project_id`, `composition_id`, révision persistée, `edit_revision`, cadence d’images, et la liste ordonnée de cibles `Range { start_us, end_us, track_ids }` ou `Clip { clip_id }`.
- `track_ids: null` désigne toutes les pistes; une liste non vide désigne les pistes choisies. Les bornes sont à la cadence de la composition et la fin est exclusive.
- L’exporteur partagé avec l’autre tâche associe chaque cible à son lettre et conserve les paramètres source des clips concernés. Ne pas écrire dans la composition et ne pas envoyer de message.

## Validation

Vérifier plages séparées, plage chevauchant un clip entier, filtres de piste, ordre/renumérotation des lettres, sélection/retrait de clip, effacement global et sélection vide. Injecter des gestes egui pour confirmer que la sélection ne change ni playhead, ni composition, ni révision, ni autosauvegarde; hors mode, confirmer que déplacement et rognage gardent leur comportement. Contrôler les bornes à 30 fps et 30000/1001, le relâchement au-delà de la timeline, un changement de montage avec cibles présentes, le partage en disposition compacte et les états Inspecteur ouvert/fermé.
