# Barre des onglets Windows — répartition de l’espace — 28 octobre 2026

## Demande

La capture jointe montre une grande zone libre à droite de la rangée d’onglets. L’utilisateur demande que les onglets cachés profitent de cette place, avec la disposition habituelle de la barre.

## Analyse du code

- `capture-user-1278x799.png` est la capture fournie. Elle montre **Studio de montage** sélectionné, **Accueil agents** et le début de **Navigateur**. Le cadre jaune/orange est une annotation; le build et le facteur DPI de la capture ne sont pas connus.
- Dans `native/track-content-desktop/src/app/shell_ui.rs::top_toolbar`, la rangée Windows réservait 280 points et plafonnait le viewport des onglets à 920 points, bien qu’aucun contrôle Windows ne soit dessiné à droite dans cette rangée.
- `workspace_tab_strip` parcourt les onglets réellement ouverts et conserve leur ordre, leur sélection et leurs commandes de fermeture. Le défilement horizontal reste disponible si la largeur ne suffit pas.

Une première superposition, [conservée ici](proposal-initial-with-projets.png), reprenait **Projets** depuis une ancienne capture. Elle était provisoire. Le statut live après build a montré que **Projets** n’était pas ouvert dans la session restaurée; cette superposition n’est donc pas la référence de l’état réel.

## Changement appliqué

Sur Windows, le viewport des onglets reçoit désormais toute la largeur disponible après le sélecteur d’espace, sans réserve fixe de 280 points ni plafond de 920 points. Les autres plateformes gardent leur réserve pour leurs commandes à droite.

## Capture post-build

![Rangée native post-build avec les trois onglets ouverts visibles](capture-post-build-header-1280x80.png)

La [capture native complète](capture-post-build-1280x820.png) vient du bundle `97d71c1c0753fd976042afb1ac3979c13eaefbcbdb91973b4e7bf3844112368f`, bundle protocol 5 et runtime CEF protocol 7, exécutable SHA-256 `1a1e276014465df2fd1b5f8065a8da163fd1584f9f268b1deb4328cddd13e976`. `agent-control status` confirme que la fenêtre restaurée a exactement trois onglets ouverts : **Studio de montage**, **Accueil agents** et **Navigateur**. Les trois apparaissent entièrement dans la rangée. L’espace après **Navigateur** reste libre parce qu’aucun autre onglet n’est ouvert; les nouvelles destinations ouvertes pourront utiliser cette largeur avant le défilement.

Au moment de la capture stable, le runtime CEF était `running`, sa vue était attachée et sa phase de présentation `visible`. La capture egui ne contient pas les pixels de la fenêtre enfant CEF; ceux-ci se capturent séparément par CDP. Le statut et la capture diffèrent sur la sous-vue Studio (le statut indique `text_audio`, la capture montre **Montage vidéo** sélectionné); cette fiche valide uniquement le bandeau commun.

## Vérifications

- Bundle compatible publié et raccourci Windows activé.
- Application lancée depuis ce bundle; `agent-control status` renvoie `running: true`.
- Capture native stable post-build enregistrée à 1280 × 820; le viewport rapporté mesure 1280 × 820 points avec `pixels_per_point = 1`. La capture antérieure pendant le démarrage de CEF est conservée sous `capture-post-build-startup-1280x820.png`.
- La capture confirme le libellé complet **Navigateur** et l’état de trois onglets. Aucun test automatisé n’a été exécuté.
- La commande de build lancée pour cette demande a expiré dans l’ordonnanceur faute de bail Cargo. Le bundle vérifié et lancé avait été publié et activé entre-temps par une autre exécution dans l’espace partagé.
