# Motion de l'interface Rust

Lire pour concevoir une transition ou critiquer un composant animé. Le sujet est l'interaction du logiciel, avec ses contraintes de saisie et de peinture natives.

## Choisir ce qui doit bouger

Déterminer l'information que le mouvement apporte : origine d'un panneau, changement de sélection, réponse à un clic, progression ou continuité d'un élément. Si un changement immédiat est plus clair, le retenir. Garder stables les zones en cours de lecture ou de saisie. Une interface professionnelle n'exige pas que tous ses éléments s'animent.

Choisir une transition cohérente avec la relation spatiale : un panneau vient du bord où il est ancré; un menu reste rattaché à son déclencheur; un changement de contenu ne doit pas donner l'impression d'une nouvelle navigation si le contexte reste identique. Limiter les mouvements simultanés qui demandent de suivre plusieurs choses à la fois.

Les fourchettes suivantes sont des points de départ proposés pour une petite interface de bureau, pas des normes Fluent, des tokens acceptés ou des mesures du logiciel :

| Cas | Proposition initiale | Critère d'ajustement |
| --- | --- | --- |
| Survol ou pression | Immédiat à environ 120 ms, variation de couleur | Retour perceptible sans retarder l'action |
| Petit menu ou révélation | Environ 100–180 ms, fondu ou déplacement court | Ancrage clair et accès immédiat aux choix |
| Panneau ou changement de disposition | Environ 160–240 ms si l'hôte le permet | Continuité sans cible fuyante ni reflow coûteux |
| Glisser/redimensionner | Réponse directe au pointeur | Aucune animation de retard sur la prise active |

Une décélération à l'entrée peut rendre le début réactif; une accélération à la sortie peut convenir à un élément qui s'efface. Pour une transition entre positions, examiner une courbe continue sans cassure. Réserver le linéaire à un mouvement dont le débit doit être constant. Ne pas ajouter de rebond qui déplace un menu ou une commande nécessaire.

## Contrat de transition

Compléter les éléments pertinents dans la spécification de la page :

- **Déclencheur et intention :** événement utilisateur ou changement de données, information à transmettre.
- **États :** état initial, cible, propriétés interpolées et éléments qui restent fixes.
- **Temps :** durée en millisecondes, courbe et éventuel délai justifié; distinguer délai d'ouverture et durée d'animation.
- **Interaction :** zone de clic pendant le mouvement, focus, capture pointeur, clavier et moment où le contrôle devient utilisable.
- **Interruption :** nouvelle demande, inversion, clics rapides, changement de projet ou fermeture; état à conserver et résultat d'une ancienne réponse asynchrone.
- **Fin :** état métier final, cleanup, arrêt des repaints et retour du focus si nécessaire.
- **Mouvement réduit :** variante immédiate ou plus discrète; indiquer si son déclenchement est existant, proposé ou non implémenté.
- **Preuve :** captures des états et, pour le temps, observation temporelle native; noter la méthode et les limites.

Lors d'une inversion, viser une reprise depuis la valeur courante plutôt qu'un redémarrage brutal depuis une extrémité. Ne pas mettre une vraie action ou sa confirmation métier en attente de la seule fin d'une animation. Un spinner n'est pas une preuve de progression : sans données de progression, garder un état indéterminé honnête.

## Application à egui et aux surfaces intégrées

Relire `Cargo.toml`/`Cargo.lock` avant de choisir une API. La version déclarée observée le 24 octobre 2026 est eframe/egui 0.33.3; cela ne prouve pas la version du binaire ouvert. La documentation de cette version expose notamment `Context::animate_bool_with_time`, `animate_value_with_time`, `request_repaint` et `request_repaint_after`.

En mode immédiat, conserver une identité stable par composant et contexte, plutôt qu'un identifiant qui change avec l'ordre d'une liste. Utiliser le temps écoulé ou les helpers d'animation, sans accumuler un pas fixe par frame. L'état d'ouverture métier reste distinct de la valeur visuelle interpolée. Vérifier qu'une interpolation de peinture ne désynchronise pas la zone cliquable, le clipping et le focus.

Demander les repaints utiles au mouvement et arrêter la boucle une fois stabilisé. Les helpers d'animation peuvent déjà les demander : lire leur contrat avant d'ajouter un repaint inconditionnel. Ne pas faire d'I/O, d'attente, de génération de média ou de calcul lourd dans le chemin de dessin pour produire une animation. Ne pas promettre 60 FPS sans mesure.

CEF et WebView2 ont leurs propres surfaces natives. Une translation egui ou un panneau peint au premier plan ne garantit pas qu'ils suivent le même mouvement ou le même ordre d'empilement. Consulter le contrat Desktop pour placement, masquage et propriété des fenêtres. Préférer un changement de placement maîtrisé ou une transition plus simple quand la composition n'est pas qualifiée. Ne pas animer directement un HWND enfant pour embellir une maquette.

Les pixels du framebuffer egui ne prouvent pas que le contenu CEF/WebView2 est visible. Pour qualifier une transition qui les recouvre, observer aussi les pixels natifs et les interactions avant, pendant et après. Les animations ne doivent ni faire disparaître une page ni voler son focus.

## Exemple de raisonnement : sélecteur au survol

Une ouverture fluide peut sembler réussie sur une image tout en se fermant quand le pointeur traverse le petit espace entre le bouton et le menu. Définir les zones de maintien, l'accès clavier et Échap avant le fondu. Vérifier l'absence de réouverture immédiate après Échap si le pointeur est resté dessus. Un changement de destination doit passer par le routage et les gardes de sauvegarde existants.

Écrire ces comportements comme propositions si le code ne les possède pas. Dans une correction ciblée de style, ne pas changer silencieusement le contrat d'ouverture déjà accepté. La préférence de mouvement réduit doit avoir une source réellement raccordée; un fondu réduit dessiné dans la spécification ne signifie pas que le logiciel le prend en charge.

## Sources primaires

Consultées le 24 octobre 2026.

- [Fluent 2 — Motion](https://fluent2.microsoft.design/motion) : fonction, cohérence, durée et courbes.
- [Windows — Motion](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/motion) : continuité, cohérence et réponse à l'utilisateur.
- [egui 0.33.3 — Context](https://docs.rs/egui/0.33.3/egui/struct.Context.html) : contrats d'animation et de repaint; choisir la version du projet.
- [W3C — Animation from interactions, niveau AAA](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html) : limitation du mouvement non essentiel. Critère Web utilisé comme repère de conception, sans certification native.
