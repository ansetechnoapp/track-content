# Outils web — panneau partagé masqué — 14 octobre 2026

## Décision de présentation

Sur `Screen::Tools`, masquer le panneau partagé à droite et les trois commandes indiquées par les flèches vertes dans la capture utilisateur : les icônes d’ancrage **À droite** et **En bas**, puis le bouton **Terminal**. Garder l’icône **Contexte actif**, ainsi que les commandes Téléchargements, démarrage/vérification de `/tools`, navigation des espaces et repli de l’état `/tools`.

La WebView occupe toute la largeur disponible et la carte d’attente reste centrée. Le masquage automatique à l’entrée et à la sortie ne modifie pas les préférences globales de disposition, l’onglet actif du panneau, ni une session Terminal déjà ouverte. Les commandes explicitement conservées gardent leur comportement; en quittant Outils web, les contrôles de panneau reviennent sur les autres écrans selon leurs préférences habituelles.

## Capture de référence et comparaison

La référence est la capture fournie avec la demande du 14 octobre 2026 (1919 × 1025), état projectless avec la carte « Votre espace de production web ». Son identité de build n’est pas visible; aucun processus Desktop n’était ouvert pour produire une capture live correspondante. La comparaison au code source confirme les contrôles de la barre `tools_mode_bar`, le panneau `Navigateur` partagé et la zone WebView centrale. La proposition conserve les libellés et l’état vide de la capture; elle supprime le contenu et l’en-tête du dock, les deux commandes d’ancrage et Terminal, puis recentre la carte dans la surface élargie.

La première génération d’image a été écartée parce qu’elle omettait ou déplaçait **Contexte actif**. Le PNG final est un montage déterministe depuis la capture utilisateur : le panneau et les annotations colorées ont été retirés, l’icône Contexte actif existante a été replacée près du bouton de repli, et la carte d’attente a été recentrée. Ce fichier est une maquette, pas une capture post-build.

## Maquette pré-code

![Outils web sans panneau partagé](outils-web-plein-largeur.png)

## Propriétaires d’implémentation et critères

- `native/track-content-desktop/src/app/work_panel_ui.rs` — ne pas rendre le panneau partagé lorsque `Screen::Tools` est actif; le dock ne doit plus réserver de largeur.
- `native/track-content-desktop/src/app/shell_ui.rs` — retirer les deux icônes d’ancrage et le bouton Terminal de `tools_mode_bar`; garder **Contexte actif**. Les autres écrans conservent leurs commandes.
- Le raccourci de visibilité et la commande d’ouverture de Terminal ne doivent pas réactiver le dock pendant `Screen::Tools`.
- Ne pas écrire `panel_visible = false` à l’entrée d’Outils web : la préférence générale doit rester telle quelle et reprendre à la sortie.
- L’état sélectionné, les vues ouvertes et les processus déjà actifs restent en mémoire; seul leur rendu est masqué dans Outils web.
- Le dock droit, l’icône d’ancrage droite, l’icône d’ancrage bas et le bouton Terminal doivent rester visibles/fonctionnels sur les autres écrans qui les proposent.

## État de vérification

La capture utilisateur et le code courant ont été comparés avant édition; l’identité du binaire de cette capture reste inconnue. La maquette est prête. Une capture live après compilation n’a pas été faite; le rendu natif post-build reste à observer.
