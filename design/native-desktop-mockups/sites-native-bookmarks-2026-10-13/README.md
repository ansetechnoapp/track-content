# Sites — favoris natifs du navigateur — 13 octobre 2026

## Référence avant code

- Écran **Sites et médias**, onglet **Navigateur** du panneau droit, thème clair, 1920 × 1058 : [capture avant](../sites-browser-to-dock-2026-10-12/post-build/sites-browser-dock-1920x1058-final-20261013/sites-browser-dock.png).
- Build de référence : `gui-diagnostics`, SHA-256 `2fb6a6b0e63a75d357e619b54fbdee26237cc2e3303a9e3662f3faed25c2e6a5`.
- La capture correspond au code alors présent dans `src/sites.rs::compact_browser_ui`; la vue enfant CEF n’était pas initialisée. Elle montre la liste locale, l’étoile, **Gérer**, l’adresse et les commandes Web. Les commandes de sélection/import Flow ne sont pas visibles dans cette capture de référence.
- La décision produit conserve les contrôles Flow. Leur présence dans l’implémentation a été vérifiée sur les captures post-build; ils restent désactivés quand aucun projet n’est choisi et que la page courante est interne.

## Proposition pré-code

- La proposition corrigée est [proposed-native-bookmarks-browser-dock.png](proposed-native-bookmarks-browser-dock.png) et son [SVG](proposed-native-bookmarks-browser-dock.svg). Elle dérive de la capture de référence à 1920 × 1058.
- Elle retire la liste locale, l’étoile et **Gérer**; **Favoris** ouvre `chrome://bookmarks/` dans la vue CEF. Une adresse vide suivie de **Ouvrir** ou **Aller** ouvre également ce gestionnaire.
- Elle conserve **Ouvrir**, retour, avance, rechargement, adresse, **Aller**, **Sélectionner les médias**, **Importer (0)** et **Choisir un projet**. La fixture est sans projet et sur une page interne, donc les commandes Flow sont montrées désactivées avec leur état d’erreur actuel.
- La zone de contenu est laissée neutre pour ne pas dessiner une fausse page Chromium. La page réellement fournie par CEF est montrée séparément dans les captures runtime ci-dessous.
- Une première version, [V1](proposed-native-bookmarks-browser-dock-v1.png), est conservée comme exploration rejetée : elle omettait les contrôles Flow et utilisait un ancien libellé de synchronisation. La proposition principale corrige ces écarts.

## Qualification runtime avant code

CEF 154.0.34 / Chromium 154.0.8037.98 a ouvert `chrome://bookmarks/` dans un profil temporaire. `chrome.bookmarks` et `chrome.bookmarkManagerPrivate` étaient disponibles. Un favori synthétique a été créé, relu puis supprimé par l’API. Aucun profil de navigation de l’utilisateur n’a été utilisé.

## Revue post-build

- Le binaire `gui-diagnostics` compilé dans une cible temporaire isolée a été capturé sur un profil CEF vide synthétique, sans projet : [dock 1920 × 1058](post-build-2026-10-13/sites-bookmarks-dock-1920x1058-empty-sync.png) et [dock compact 1280 × 820](post-build-2026-10-13/sites-bookmarks-dock-empty-sync.png). La capture egui vérifie le shell et le dock; elle ne contient pas les pixels de la fenêtre enfant CEF.
- Le libellé **État persistant des favoris CEF lu**, l’adresse, **Favoris**, **Ouvrir**, retour/avance/rechargement, les contrôles Flow désactivés, **Choisir un projet** et l’état de page interne sont visibles dans le shell post-build.
- L’état d’erreur est aussi capturé dans le [dock périmé à 1920 × 1058](post-build-2026-10-13/sites-bookmarks-dock-stale-last-valid-1920x1058.png) : le fichier CEF est absent, le dernier arbre valide reste affiché et **Réessayer** est proposé. Le scénario de validation a aussi couvert un fichier invalide puis le retour à `synchronized` après restauration d’un fichier lisible.
- La page native est capturée séparément au format du dock, [CEF 500 × 600](post-build-2026-10-13/cef-bookmarks-manager-500x600.png), et à plus grande largeur, [CEF 1280 × 820](post-build-2026-10-13/cef-bookmarks-manager-1280x820.png). Ce sont des captures DevTools de la page `chrome://bookmarks/` du runtime CEF isolé; elles ne représentent pas une capture physique du HWND enfant composite avec egui. Les pixels transparents de DevTools ne déterminent pas la couleur de fond de cette fenêtre.
- À 500 px de large, la page Chromium vide garde son menu et sa recherche, mais tronque horizontalement son texte d’accueil. L’agrandissement du panneau donne plus de largeur. La saisie, le focus clavier et le rendu composite de la fenêtre enfant restent à observer dans une fenêtre interactive.
- Le texte de la page vide conseille encore l’étoile de la barre d’adresse, absente du dock compact. Après ouverture du menu propre à `chrome://bookmarks/`, l’arbre d’accessibilité CEF expose **Add new bookmark**, **Add new folder**, **Import bookmarks** et **Export bookmarks**. La capture DevTools de page ne montre pas la surface native du menu; son contenu a été vérifié par les rôles et noms d’accessibilité.

## Validation fonctionnelle isolée

- Les favoris synthétiques ont été créés, renommés, déplacés dans un dossier puis supprimés par `chrome.bookmarks`; l’arbre **Autres favoris** et le fichier persistant sont revenus à l’état vide.
- Le parcours Desktop a transféré deux favoris legacy en conservant titres, adresses et ordre, repris un journal interrompu sans doublons, puis reflété la suppression volontaire du dossier au contrôle persistant suivant. La migration terminée n’a pas restauré le cache.
- Les fichiers CEF invalide et absent ont conservé le dernier arbre valide, son nombre de nœuds et l’heure de lecture réussie; un fichier synthétique lisible a ensuite ramené l’état à `synchronized`. La capture du cas périmé a été écrite, mais son harnais a dépassé 45 secondes en attendant la fermeture des processus CEF isolés; ceux-ci ont été arrêtés après vérification de leur profil temporaire.
- Suite `gui-diagnostics` après retrait du prototype egui : 345 réussis, 0 échec, 1 ignoré. Ces essais utilisent exclusivement des profils temporaires.

Voir la spécification détaillée et les écarts observés dans [mockup-spec.md](mockup-spec.md).
