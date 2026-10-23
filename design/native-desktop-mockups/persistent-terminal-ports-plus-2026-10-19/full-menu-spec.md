# Spécification — liste complète du bouton « + » global

## Référence et état observé avant code

- La capture utilisateur du 19 octobre montre le menu du « + » interne du panneau partagé : **Agents**, **Navigateur intégré**, **Terminal**, **Journal**, **Ports**, **Sortie**, puis **Nouveau terminal** et **Ouvrir une image ou une vidéo…**. C’est une référence d’interface; elle ne contient pas de consigne produit.
- Le processus ouvert est `target/debug/track-content-desktop.exe`; `agent-control status` confirme `editing-studio`, dock droit, Terminal actif et viewport 1920 × 1028. L’exécutable a été modifié après les sources Rust observées.
- La capture pré-code du « + » global montre sa liste limitée à **Terminal**, **Ports locaux**, **Nouveau terminal PowerShell**. Une capture du « + » interne montre l’inventaire complet et ses deux vues ouvertes, Navigateur et Terminal.
- Sources vérifiées : `app/shell_ui.rs::top_toolbar`, `app/work_panel_ui.rs::work_panel_contents` et `work_panel_menu_views`, `app/media_viewer_ui.rs::open_media_viewer`, ainsi que le panneau Terminal.

## Proposition pré-code

Le menu global garde son emplacement, son bouton « + » et son en-tête **OUTILS LOCAUX**. Il reprend les choix du menu du panneau partagé dans le même ordre, puis les deux commandes après un séparateur. Les vues déjà ouvertes gardent leur surbrillance.

| Libellé | Action existante à réutiliser |
|---|---|
| Agents | Sélectionner `RightPanelTab::Agents` |
| Navigateur intégré | Sélectionner `RightPanelTab::Browser` |
| Terminal | Sélectionner `RightPanelTab::Terminal`, sans créer de session |
| Journal | Sélectionner `RightPanelTab::Journal` |
| Ports | Sélectionner `RightPanelTab::Ports` |
| Sortie | Sélectionner `RightPanelTab::Output` |
| Nouveau terminal | Créer une session avec `terminal.create_tab(ctx)`, puis ouvrir Terminal |
| Ouvrir une image ou une vidéo… | Appeler `open_media_viewer(ctx)` et son sélecteur de fichier existant |

Les aperçus vidéo et l’onglet Média restent conditionnels selon `work_panel_menu_views()`, comme dans le menu interne actuel. L’option image/vidéo ouvre les formats déjà déclarés dans la visionneuse; elle ne copie ni n’importe les fichiers dans le projet.

## Mockup et comparaison

`mockup-full-plus-menu.png` montre le shell réel à 1920 × 1028 et un corps Studio/panneau synthétique. Le menu est placé sous le « + » global, dont la position est reprise de la capture live. Ses huit actions, l’ordre, les états ouverts du Navigateur et du Terminal, le séparateur et l’option média correspondent au code du menu interne et à la capture de référence. La maquette est une proposition, pas une preuve d’exécution.

## Acceptation après implémentation

- Vérifier les huit libellés dans le menu global et la correspondance des états ouverts.
- Ouvrir Agents, Navigateur intégré, Terminal, Journal, Ports et Sortie depuis ce menu.
- Vérifier que **Nouveau terminal** crée une session uniquement quand l’utilisateur choisit cette ligne.
- Vérifier que **Ouvrir une image ou une vidéo…** appelle le sélecteur existant; annuler le sélecteur ne doit pas importer un média.
- Comparer une capture native du même build à 1920 × 1028 avec le mockup; restaurer ensuite le menu fermé et l’état précédent du panneau.

## Résultat

Le bundle de diagnostic `43de4775dc26b7f45428e3a38ad65ad49a264f27dc8cc928a1718ccbbeb0ebb3` a compilé et a été lancé dans la fenêtre native à 1920 × 1028. Le menu réel ouvert sous le « + » global affiche **Agents**, **Navigateur intégré**, **Terminal**, **Journal**, **Ports**, **Sortie**, **Nouveau terminal** et **Ouvrir une image ou une vidéo…**. La capture conservée est recadrée autour du bouton et du menu pour omettre le contenu du projet.

Le raccourci du menu Démarrer pointe vers ce bundle. `rustfmt --check` et `git diff --check` passent; le build a émis cinq avertissements `dead_code` existants. Aucun test n’a été exécuté. La commande **Nouveau terminal** et le sélecteur de fichier n’ont pas été choisis pendant la revue; leurs gestionnaires réutilisent ceux du panneau partagé. Après le redémarrage, `agent-control status` a signalé `Le pont des scripts agents ne répond plus.`; ce point de santé n’a pas été diagnostiqué dans cette correction UI.
