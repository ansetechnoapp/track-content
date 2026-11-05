# Spécification d’implémentation — panneau Script source

## Correspondance avec l’interface

| Élément | Présentation | Comportement conservé |
|---|---|---|
| Onglets | Ligne adaptative avec soulignement sous chaque onglet actif; retour selon l’espace utile (deux rangées à 240 points, trois à 190) | Script, Mises en scène et Bibliothèque gardent leurs actions et conditions de disponibilité |
| Éditeur | Deux à cinq lignes visuelles dans un viewport borné entre 40 et 160 points; son propre défilement garde le texte long éditable | Édition et `TextAudioEdit::SetScript` inchangés |
| En-tête de liste | Libellé Passages et bouton `+ Passage` d’environ 100 × 28 points; désactivé sans script, à la limite ou au curseur de fin | Passage créé au curseur, à partir du script entier, jusqu’à quatre secondes, état En travail et timing estimé |
| Carte de passage | Statut, plage, origine importé/estimé et texte complet; indication « Aucun mot minuté » si le passage n’a aucun jeton | La sélection appelle `select_passage` |
| Grille de mots | Trois colonnes à 380 points et plus; deux de 194 à 379 points; une sous 194 points | Sélection de mot, curseur et sélection du clip lié inchangés; l’infobulle expose le groupe éventuel et le minutage à la microseconde |
| Groupes | Boutons en rangée adaptative, libellé et nombre de mots; le chip correspondant est mis en évidence après sélection | Sélection du groupe, curseur au premier token et sélection du clip lié existant; sans lien valide, aucun clip antérieur ne reste sélectionné |
| Diagnostics | Compte distinct sous les cartes | Même diagnostic de composition |

## Règles de mise en page

- Garder les zones de défilement de l’éditeur et de la liste des passages comme deux voisines indépendantes; ne pas imbriquer la liste dans le défilement de l’éditeur.
- `script_panel` reçoit la hauteur réelle de son rectangle alloué; après avoir mesuré l’en-tête, il transmet la hauteur visible à `script_panel_contents`. Le champ reçoit 25 % de cette mesure, bornés entre 40 et 160 points; une `ScrollArea` à hauteur bornée contient les longues chaînes et laisse la liste des passages séparément accessible. Mesurer sa largeur dans le panneau parent avant d’entrer dans la `ScrollArea`, puis donner cette largeur à `TextEdit::desired_width`; la largeur de l’UI interne peut déjà être rétrécie par le contenu. `desired_rows` varie de deux à cinq lignes.
- La liste des passages remplit le reste du panneau et défile indépendamment; son viewport contient les cartes, les mots, les groupes et les diagnostics.
- Les onglets sont posés dans `horizontal_wrapped`; mesurer leurs rectangles individuellement pour dessiner le soulignement au bon niveau lorsque la barre s’enroule.
- Les cartes utilisent la palette `PANEL`, `PANEL_RAISED`, `SEPARATOR`, `TEXT`, `TEXT_MUTED`, `ACCENT` et `WARNING` du thème du Studio.
- Les boutons mot/groupe utilisent `horizontal_wrapped`, une largeur calculée par nombre de colonnes, un minimum de 52 points de haut et un habillage du texte.
- Le nombre de colonnes descend à deux sous 380 points et à une seule sous 194 points utiles afin que la grille ne déborde pas.
- Formater les temps depuis `i64` en microsecondes, sans conversion de données ni modification de l’état de composition. Afficher les centièmes sous 380 points de contenu utile et les millièmes à partir de 380 points; augmenter jusqu’à six décimales si les bornes d’un intervalle positif s’arrondiraient à la même valeur.
- La plage du passage affiche son unité en secondes et retire les zéros décimaux finaux; son infobulle et celle des mots conservent les six décimales calculées depuis les microsecondes.
- Afficher le texte de passage entier; l’habillage évite la troncature à 54 caractères.

## Limites

Les horaires visibles sont arrondis à la précision d’affichage; les valeurs internes gardent leurs microsecondes. L’interface ne modifie aucune donnée de projet lors du rendu ou de la capture diagnostique. La fenêtre native a une taille intérieure minimale de 980 × 680 points. Les variantes de panneau à 240 et 190 points sont des stress tests forcés dans la surface large à 1920 × 1028, pas des tailles de fenêtre prises en charge. La disposition empilée ignore cette surcharge de largeur; le harnais refuse donc cette combinaison. La capture à 190 points montre les onglets empilés et le champ étroit; la grille à une colonne s’applique sous 194 points, mais la capture statique ne valide pas son défilement par geste.

## Implémentation et preuve

Les adaptations UI appartiennent à `native/track-content-desktop/src/app/editing_studio_text_audio_ui.rs`. La capture diagnostique doit utiliser une fixture synthétique isolée et un exécutable construit depuis les sources locales; le binaire Desktop déjà ouvert n’est pas remplacé. Aucun test n’est requis pour ce changement UI. La compilation ciblée et les captures sont consignées dans le README une fois réalisées.
