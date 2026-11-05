# Plage de dézoom de la timeline du Studio

## Faits observés

- La capture montre la timeline du Studio de montage avec le contenu de la composition occupant presque toute la largeur disponible.
- La vidéo attachée dure 33 ms à 30 i/s et ne contient qu’une image; elle ne montre pas le geste de zoom.
- Dans le code, le zoom minimum était `1×`, et `1×` représente déjà toute la durée de la composition. Le bouton ne pouvait donc pas montrer une fenêtre plus large.

## Cause confirmée

La borne basse `1×` était répétée dans le bouton, le curseur, les calculs de plage, la normalisation de la vue, le validateur Rust et le schéma JSON de `studio_timeline`. L’échelle de la vue de composition plafonnait aussi sa durée visible à la durée de la composition, ce qui aurait neutralisé un multiplicateur inférieur à `1×`.

## Résolution appliquée

- La plage de zoom commence à `0.1×`; l’ajustement complet reste `1×` et le bouton **Ajuster toute la durée à l’écran** ramène toujours à ce cadrage.
- La règle temporelle peut dépasser la fin de la composition sous `1×`, laissant un espace visible où déposer un clip.
- Le slider, le zoom ancré à la tête de lecture, le validateur Rust, le schéma JSON et la commande de vue Agent emploient la même borne. Aucun contenu de montage n’est modifié par le changement.
- La recherche UX s’appuie sur les aides officielles de [Final Cut Pro](https://support.apple.com/en-gb/guide/final-cut-pro/ver4e2edcc/mac), [Premiere Pro](https://helpx.adobe.com/premiere/desktop/edit-projects/change-clip-sequence/navigation-controls-in-the-timeline.html) et [DaVinci Resolve 20](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-20-Beginners-Guide.pdf?_v=1757574012000), qui séparent l’ajustement global du zoom personnalisé.

## Audit des autres sections

- **Montage vidéo** et **Timeline** affichent le même éditeur de composition et partagent son état de zoom; la borne `0.1×` s’applique donc aux deux. Leurs graduations maintiennent au moins 76 px d’écart, même si la largeur disponible exige un intervalle supérieur à la liste standard.
- **Visuels du script** possède une timeline indépendante avec un minimum relatif à la durée et à la largeur visible : le dézoom descend à `0.1×` de l’échelle ajustée, retire le défilement horizontal à sa borne basse et prolonge la règle jusqu’à dix fois la durée. Les graduations suivent la densité de pixels avec des pas adaptatifs.
- **Texte & audio** utilise déjà dans le code courant une échelle ajustée, les commandes −/curseur/+/Tout ajuster et la borne basse `0.1×`; règle, segments, curseur et clic de position partagent cette échelle. L’audit a aussi corrigé les graduations fixes à 30 s, illisibles lorsque la règle s’étend à 10×, pour choisir un intervalle d’au moins 60 points selon les pixels par seconde, y compris au-delà du dernier pas prédéfini. La capture live prise dans la session sur **Texte & audio** ne montre pas ces commandes : son binaire est antérieur à cette version du code.
- L’aperçu web des segments parlés utilise une bande proportionnelle sans zoom ni défilement horizontal; il montre toujours toute la durée et ne partage pas la butée observée dans les timelines interactives.
- Les autres occurrences de timeline repérées dans Comparaison, Frames de conception et Propositions créatives sont des séquences/listes ou des aperçus, sans axe temporel zoomable distinct.

## Prévention et validation

Quand une plage de zoom est étendue, harmoniser ses bornes dans l’interaction, le rendu de la règle, le panoramique, les commandes Agent, leur schéma et le dépôt de clips. Le filtre Cargo `zoom` passe avec 11 tests réussis, couvrant Montage/Timeline, Texte & audio et Visuels du script; il a aussi compilé le test de composition dont le chemin de module avait été corrigé. Le filtre `timeline` séparé a expiré en attente du verrou partagé, mais le filtre `zoom` couvre les régressions concernées. `rustfmt --check` passe pour `app_state.rs` et Visuels du script; le fichier Texte/Audio conserve des différences de formatage préexistantes hors des régions modifiées. `git diff --check` ne signale pas d’espace blanc invalide. Le build d’application et la capture post-build restent à faire; l’état interactif reste à qualifier.
