# Refonte visuelle du Navigateur Chromium — 14 octobre 2026

**Statut : V1 insuffisante après comparaison avec l’écran réel; elle n’est pas retenue comme direction.** Elle changeait surtout la palette tout en gardant la même disposition. Voir la [proposition V2](../browser-chromium-redesign-v2-2026-10-14/README.md). Aucun code de l’application n’a été modifié.

Cette proposition cible l’écran natif **Navigateur** (Screen::Browser) dans la fenêtre Windows de Track Content Desktop. Elle recompose le chrome de l’application autour du navigateur Chromium intégré, tout en conservant la page Google et les contrôles de Chromium tels qu’ils sont dans l’état observé.

![Proposition de refonte visuelle du Navigateur](proposition-visuelle.png)

## État et capture de référence

- Écran actif observé dans Track Content Desktop : Navigateur, panneau partagé masqué.
- Fenêtre complète : 1296 × 859 pixels; framebuffer egui : 1280 × 820 points, échelle 1.
- Build actif : SHA-256 ccdf0d5516ae7f5b3320c991aac6fd15606311210c303d7ca1a5e7223585d829.
- Le profil CEF réel affiche deux onglets Google; le premier est actif. La cible Flow est « Une minute pour commencer ». Les actions média sont désactivées, et les deux avertissements du pied de page sont visibles.
- La capture complète [baseline-full-window-live.png](baseline-full-window-live.png) montre la fenêtre composée avec l’enfant CEF. [baseline-egui-frame.png](baseline-egui-frame.png) isole le framebuffer natif; [baseline-cef-first-tab.png](baseline-cef-first-tab.png) et [baseline-cef-second-tab.png](baseline-cef-second-tab.png) montrent séparément les deux pages via CDP.
- Ces captures sont des observations réelles du profil utilisateur, pas des fixtures. L’état n’a pas été remplacé par des données synthétiques.

## Comparaison code–capture

L’écran est rendu par [workspace_screens_ui.rs](../../../native/track-content-desktop/src/app/workspace_screens_ui.rs), qui délègue à SitesWorkspace::navigator_browser_ui. L’en-tête, les actions, les états Flow et la zone CEF sont assemblés dans [sites.rs](../../../native/track-content-desktop/src/sites.rs). La liste verticale des pages est dans [browser_tab_rail.rs](../../../native/track-content-desktop/src/sites/browser_tab_rail.rs), et le contexte projet ainsi que les commandes Flow sont dans [flow_browser/ui.rs](../../../native/track-content-desktop/src/sites/flow_browser/ui.rs).

La capture correspond aux contrôles du code : titre **Navigateur intégré**, indicateur **FLOW**, cible **PROJET CIBLE**, actions média désactivées, **Favoris**, bouton de retour, rail **ONGLETS** avec le compteur 02, bouton +, deux lignes **Google** et bouton de fermeture sur la ligne active. La capture complète ajoute les pixels réels de l’adresse google.com, de la barre de favoris Chromium (Track Content) et de la page active. Les deux messages et le bouton **Fermer** au bas de la fenêtre correspondent aux états Flow courants. Aucun contrôle supplémentaire n’a été inféré du seul framebuffer egui.

## Intention de la proposition

Le mockup remplace les surfaces vert pâle et peu contrastées du chrome Track Content par un en-tête et un rail graphite, un accent vert lisible, des contrôles mieux groupés, puis conserve une grande surface blanche pour Chromium. Le contraste fort distingue clairement le navigateur d’application de la page Web affichée.

Le mockup garde les libellés, la cible projet, le nombre et l’ordre des onglets, la sélection active, les avertissements, l’état désactivé des actions média et les commandes Chromium visibles. La page Google est reproduite pour situer l’écran; son contenu reste la propriété de la page CEF et ne fait pas partie de la refonte d’interface. Aucun nouveau contrôle, projet, onglet, statut ou parcours n’est proposé.

La proposition séparée de **sessions navigateur isolées** reste distincte : ce mockup ne présente pas son sélecteur pré-code comme une fonctionnalité déjà présente.

## Revue de l’image générée

L’image a été comparée à la capture complète et au code des quatre propriétaires ci-dessus. Les libellés Track Content, deux onglets, sélection, cible et avertissements correspondent à l’état observé. L’image conserve les contrôles d’adresse, retour/avance, actualisation, favori, profil et menu Chromium, sans les recopier dans l’en-tête Track Content. La direction graphite/forêt est une proposition de style; elle ne modifie aucune action.

Le visuel a été produit avec l’outil intégré imagegen, en s’appuyant sur baseline-full-window-live.png. La page Web est une représentation visuelle de l’image de référence, pas une capture post-implémentation. Le fichier de prompt exact est [prompt.txt](prompt.txt), et la spécification de mise en page est [implementation-spec.md](implementation-spec.md).

## Limites de la revue

La capture vérifie l’état large de la fenêtre avec deux pages ouvertes. Les interactions (fermer, créer, redimensionner, retour, Favoris, Flow), l’état sans page et les largeurs réduites n’ont pas été rejoués. Aucun changement Rust ni test n’a été effectué. Le mode navigateur contrôlé n’a servi qu’à capturer les pages via CDP; le mode manuel a été rétabli ensuite. L’application reste ouverte sur l’écran Navigateur.
