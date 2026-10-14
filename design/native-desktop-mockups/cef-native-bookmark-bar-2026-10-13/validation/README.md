# Barre native CEF et suppression de la bande vide — 13 octobre 2026

## Captures revues

- [Dock inférieur](bottom-initial.png) et [dock réduit](bottom-shrunk.png) : adresse, favoris et page Chromium visibles, bande signalée en vert supprimée.
- [Dock droit compact](right-compact.png) : largeur de 330 points conservée, boutons médias/projet repliés, débordement des favoris fourni par Chromium.
- [Menu contextuel réel](native-context-menu.png) : ouvrir, renommer, couper/copier/coller, supprimer, ajouter page/dossier, gestionnaire et affichage de la barre. Profil synthétique, aucune donnée utilisateur importée par le test.

Les captures GDI contiennent le shell et les vrais pixels des fenêtres CEF. Aucun favori n’est dessiné dans egui. La maquette préalable `inline-native-target.png` est une cible; ces images constituent les preuves après compilation.

## Contrôles et résultats

| Contrôle | Preuve | Résultat |
|---|---|---|
| Dock droit : réduction, relâchement, agrandissement, 240 mouvements continus | [right-resize.json](right-resize.json) | Succès, géométrie et pixels validés |
| Dock inférieur : même séquence | [bottom-resize.json](bottom-resize.json) | Succès, géométrie et pixels validés |
| API natives : dossiers, ajout, modification, déplacement, suppression | [bookmarks-live.json](bookmarks-live.json) | Succès |
| Enregistrement pendant l’exécution | Même rapport | Modification constatée dans `Default/Bookmarks` après 2 541 ms |
| Cache local : arbre vide, fichier absent/invalide, retour après rétablissement | Même rapport | Succès; dernier arbre valide conservé en état `stale` |
| Accessibilité de la barre native | Même rapport | `BookmarkBarView`, nom `Favoris`, PID CEF authentifié |
| Popup puis fermeture | Même rapport | Popup présente puis absente; une seule page active restante |
| Plein écran puis retour | Même rapport | Succès, barre native rétablie |
| Tests Rust du Desktop | [rust-tests.log](rust-tests.log) | 347 réussis, 0 échec, 1 ignoré |

Les contrôles GUI proviennent du binaire `68918426e3d7c26df6efda3a269d0fd6c2ebdbd01da841b72e898579926d563a`. Le rapport des favoris identifie son propre binaire `a361b5448c3c26d0bc9a1e5302a797ad5020fdc32ec66f7dbaae3ddb52e0f0d9`. Tous deux contiennent la correction du conteneur natif et de la rangée compacte. Le runtime partagé testé est décrit par [runtime.json](runtime.json), DLL `8150cb7933871af3ab58e26a4e05b3720f94e828ea6b205bdbb9111ea3010d82`.

## Audit et corrections

1. **Barre native absente en type popup.** `SetAsChild` et CEF Views ne fournissent pas `BookmarkBarView` dans ce runtime. La fenêtre Chrome normale créée par le composant garde son type, son profil et ses callbacks; elle est placée dans le conteneur enfant créé par ce même composant.
2. **Bande vide.** La région de fenêtre supérieure laissait les pixels de la bande Chrome visibles. Le conteneur découpe physiquement cette bande. Windows UI Automation mesure la toolbar; aucun décalage fixe ne remplace la mesure.
3. **Largeur compacte.** Un groupe horizontal indivisible forçait le dock à 388 points. Les boutons utilisent maintenant la rangée repliable commune; test aux largeurs 260, 330, 500 et 720 et preuve GUI à 330.
4. **Sauvegarde différée.** L’essai initial ne produisait pas le fichier dans les 30 secondes, alors que la fermeture l’enregistrait. Chromium M154 maintient une barrière de tâches `BEST_EFFORT` jusqu’à la fin du démarrage. CEF possède sa boucle et les jalons Chrome ne sont pas tous signalés. La configuration native borne le délai de secours `ImprovedStartupBestEffortDelay` à 5 secondes, désactive l’attente des onglets/session Chrome et conserve l’écrivain natif. L’essai suivant constate la sauvegarde pendant l’exécution en environ 2,5 secondes, puis la lecture périodique Desktop. Aucun fichier de favoris réel n’est écrit par Track Content.
5. **Erreur de lecture.** Le cache conserve l’arbre et la date de dernière réussite; aucune restauration automatique ne remplace une suppression volontaire.

Sources primaires M154 : [prise en charge de la barre par type de fenêtre](https://github.com/chromium/chromium/blob/154.0.8037.98/chrome/browser/ui/window_feature_controller/window_feature_controller.cc), [barrière de démarrage](https://github.com/chromium/chromium/blob/154.0.8037.98/content/browser/browser_main_loop.cc), [délai de secours Chromium](https://github.com/chromium/chromium/blob/154.0.8037.98/chrome/browser/after_startup_task_utils.cc), [paramètres natifs](https://github.com/chromium/chromium/blob/154.0.8037.98/chrome/common/chrome_features.cc), [écrivain des favoris](https://github.com/chromium/chromium/blob/154.0.8037.98/components/bookmarks/browser/bookmark_storage.cc).

## Limites

Les profils, pages HTTP, favoris et erreurs de fichier sont synthétiques. Ces contrôles ne qualifient pas Google connecté, un import Flow authentifié, les extensions tierces ni toutes les configurations multi-écran/DPI. Les commandes médias et leurs états sont conservés et couverts par les tests de disposition; aucun crédit de génération n’a été consommé. Les résultats n’affirment pas l’absence de tout bug possible.
