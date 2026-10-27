# Barre de timeline — vérification et comportements — 26 octobre 2026

## Source de la proposition

La [capture live](baseline/native-live-current-988b2fd8.png) vient du Studio natif visible le 26 octobre, bundle `988b2fd8c790bbaf2acfa9be99770ccbabe7c7d1c14949143272213c58831786`. Le [recadrage de la barre](baseline/timeline-toolbar-live-current-988b2fd8.png) isole les boutons visibles dans la capture de l’utilisateur. La [maquette](toolbar-functional-controls-proposal.png) conserve ces pixels et met en évidence les trois icônes que l’audit source a trouvées sans action.

La capture utilisateur montre **Montage vidéo**; la capture live correspondante était dans **Timeline**. Le code partagé dessine la même barre et les mêmes commandes dans les deux vues; le bouton d’ajout séparé varie selon la vue.

## Inventaire de la zone rouge

| Outil | Comportement attendu | État au début de cette demande |
|---|---|---|
| Sélection (pointeur) | Revenir à la sélection normale et annuler une liaison en attente. | Le pointeur était déjà le mode par défaut et les clips étaient sélectionnables; son bouton ne faisait rien. |
| Annuler / Rétablir | Rejouer l’historique de la composition et se désactiver quand la pile est vide. | Action reliée à l’historique natif. |
| Couper | Diviser le clip sélectionné à la tête de lecture; s’activer uniquement quand la coupe est possible. | Action reliée au modèle et raccourci Ctrl+B. |
| Supprimer | Retirer le clip sélectionné en gardant le silence créé. | Action reliée au modèle. |
| Supprimer et raccorder | Retirer la durée du clip et décaler les clips suivants des pistes. | Action reliée au modèle. |
| Image précédente / suivante | Déplacer la tête de lecture d’une image selon la cadence de la composition, avec bornage. | Action reliée au curseur. |
| Position numérique | Déplacer la tête de lecture à la position saisie. | Action reliée au curseur. |
| Enregistrement micro | Démarrer puis arrêter une capture audio réelle, puis l’ajouter comme voix off au curseur de départ. | Inactif, sans gestionnaire. |
| Aimantation | Activer ou désactiver l’aimantation à la tête de lecture et aux bords des autres clips pendant le glisser. | Inactif, sans gestionnaire. |
| Lier des clips | Lier un clip sélectionné à un autre, déplacer les membres ensemble, et pouvoir délier le groupe. | Inactif, sans gestionnaire. |
| Zoom − / curseur / + | Changer le facteur de zoom en gardant la tête de lecture dans la même position écran. | Relié au viewport. |
| Ajuster | Revenir à l’affichage de toute la durée. | Relié au viewport. |

Les icônes de piste à droite de la zone rouge (verrou, œil, haut-parleur, menu) sont hors de cette demande. Le modèle n’enregistre toujours pas ces états par piste.

## Comportement proposé pour les trois commandes inactives

- **Microphone :** utiliser FFmpeg et l’entrée audio disponible du système. Le premier clic démarre la capture au curseur; un second clic l’arrête, importe le WAV en tant que voix off et le place à l’heure de départ. L’état d’enregistrement est visible. Une erreur d’accès ou d’absence de périphérique apparaît dans le Studio; aucune capture ne commence sans clic explicite.
- **Aimantation :** l’état est visible et conservé pendant la session. Quand il est activé, les déplacements et trims s’alignent sur la tête de lecture et les débuts/fins des autres clips dans une tolérance proportionnelle au zoom. Quand il est désactivé, la quantification à l’image déjà présente reste en place.
- **Liaison :** sélectionner un clip, activer la liaison, puis sélectionner le clip cible pour créer un groupe. Cliquer le bouton sur un clip lié le retire du groupe; le pointeur annule un appariement en attente. Déplacer un membre déplace le groupe par le même delta; les trims restent locaux au clip ciblé. Les groupes sont sauvegardés avec la composition et les identifiants supprimés sont nettoyés.

## Qualification requise

La validation doit couvrir les actions et leurs conditions d’activation dans le modèle, le rendu visuel de la barre, et les clics de la fenêtre native compilée. Le test du microphone utilise une source audio synthétique dans le banc de test; aucun enregistrement physique du microphone de l’utilisateur ne sert de test. Le test de liaison doit couvrir vidéo, audio et texte, le déplacement, l’annulation/rétablissement et la persistance JSON. La capture finale doit identifier l’exécutable et la composition, sans modifier le montage utilisateur.

## Résultats de qualification — 27 octobre 2026

Les **16 commandes** de la zone rouge sont reliées à des actions. La flèche annule maintenant une liaison en attente; le microphone, l’aimantation et la liaison ont reçu un état et un comportement; le zoom et l’ajustement gardent leur état de viewport. Les boutons restent désactivés quand l’action n’est pas applicable (par exemple Couper sans coupe possible ou Ajuster quand la vue est déjà entière).

| Commandes | Preuve automatisée | Résultat |
|---|---|---|
| Sélection | Annule l’appariement de liaison en attente. | Test de sélection réussi. |
| Annuler / Rétablir | Historique d’édition; les tests de liaison et de révision exercent annulation et rétablissement. | Tests réussis. |
| Couper | Coupe à la tête de lecture; conserve le mapping source et ajoute le second segment au groupe lié. | Tests de coupe réussis. |
| Supprimer / supprimer et raccorder | Les éditions de timeline couvrent suppression simple et raccord sur les clips vidéo, texte et audio. | Suite complète réussie. |
| Image précédente / champ de position / image suivante | Pas d’une image selon la cadence; clamp de la position numérique aux limites. | Test ciblé réussi. |
| Microphone | Démarrage/arrêt FFmpeg `lavfi`, WAV finalisé et non vide; les périphériques DirectShow sont filtrés pour éviter haut-parleurs et loopback. | Test synthétique ciblé réussi (**1/1**). Aucun microphone physique n’a été ouvert. |
| Aimantation | Bascule activée/désactivée et alignement au curseur dans la tolérance en pixels pendant le déplacement. | Tests ciblés réussis. |
| Liaison | Liaison vidéo/texte/audio, déplacement groupé, annulation/rétablissement et déliaison. | Tests ciblés réussis. |
| Zoom − / curseur / zoom + / Ajuster | Zoom conservant l’ancre du curseur; réduction, valeur de curseur, agrandissement et retour à zoom 1/début 0. | Test ciblé réussi (**1/1**). |

Après recompilation du harnais, la suite générale a donné **520 réussis, 0 échec, 3 ignorés**. Le test du microphone (normalement ignoré) a été exécuté séparément et a réussi; le test zoom/ajustement ajouté pour cette barre a aussi réussi. `cargo check --locked --offline --jobs 1 --bin track-content-desktop` a réussi (53 avertissements Rust existants). `git diff --check` passe.

La fenêtre Desktop était ouverte sur **Texte et audio**, avec le projet **Expérience avec une bouteille Mirinda**, `dirty=false` et aucun worker actif; elle ne montrait pas la barre de la capture. Aucun clic live n’a été effectué et le montage utilisateur n’a pas été manipulé. Le dernier `cargo build` n’a pas pu remplacer `target/debug/track-content-desktop.exe`, verrouillé par cette fenêtre (`Access is denied`). La vérification couvre donc la compilation de production et les comportements automatisés, pas des clics dans la fenêtre ni un microphone physique. Le build Rust du harnais de test a émis 48 avertissements, sans échec.
