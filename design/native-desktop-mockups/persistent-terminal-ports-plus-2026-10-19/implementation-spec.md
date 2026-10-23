# Spécification — accès Terminal et Ports

## État de départ observé

- Build : bundle de diagnostic 65d8dd49a7b65a0810c85cbd487d8a7a28bb41c76d6eb12ec4c853c03100db2c, produit par Build-AgentUpdate.mjs --diagnostics.
- Écran : Studio de montage avec Navigateur dans le dock droit, 1280 × 820 px.
- Capture de référence conservée localement : C:/Users/kevin/AppData/Local/Temp/track-content-plus-baseline-2026-10-19.jpg. Elle n’est pas dans le dépôt, car elle contient le contenu du projet actif.
- L’interface capturée ne montre pas le rail d’onglets partagé ni son « + ». Le code courant les dessine dans work_panel_ui.rs; cette différence est documentée comme non résolue.

## Comportement implémenté

1. Bouton texte « + » d’environ 30 × 30 px dans top_toolbar, entre Contexte actif et les icônes de dock. Il est visible sur les écrans qui utilisent cette barre, y compris Studio de montage, même quand le dock contient le Navigateur.
2. Au clic, ouvrir un menu de largeur minimale 200 px intitulé « OUTILS LOCAUX » avec ces actions :
   - **Terminal** : ouvrir le panneau partagé sur l’onglet Terminal. La session existante reste sélectionnée; si aucune session n’existe, le panneau présente son action « + Nouveau terminal ».
   - **Ports locaux** : ouvrir le panneau partagé sur l’onglet Ports.
   - **Nouveau terminal PowerShell** : créer et sélectionner une nouvelle session PowerShell, puis afficher Terminal.
3. Réutiliser choose_right_panel_tab et terminal.create_tab(ctx); ne pas introduire un second stockage de l’onglet actif.
4. Garder le panneau à droite dans les deux studios, conformément à l’état courant. Le bouton ne démarre aucun terminal tant que l’action nommée « Nouveau terminal PowerShell » n’est pas choisie.
5. Garder les surfaces Outils web et Navigateur conformes à leurs parcours actuels : top_toolbar est remplacée sur Outils web et absente sur Navigateur.

## Revue de la maquette

- Le contrôle « + » est placé avant les icônes de dock dans l’ordre de construction RTL; il apparaît physiquement entre Contexte actif et le dock droit.
- Les autres icônes du bandeau sont décalées à gauche pour libérer cet emplacement; le sélecteur de section reste ancré à droite.
- Le menu ne contient que des actions existantes dans le modèle partagé; les libellés et le corps synthétique sont explicitement distingués de l’interface déjà en place.

## Vérification post-build

- Bundle c36fc5e6553154a190108f9e5f2f6fba54579797ccf0b59e5e9e64e10128d5bf, publié avec Build-AgentUpdate.mjs --diagnostics, puis ouvert dans la fenêtre native.
- La capture live confirme la présence du « + » à côté des contrôles de dock. Son menu ouvert affiche les trois libellés prévus; la version anonymisée est dans post-build-plus-menu.png.
- Le parcours **Terminal** a ouvert le panneau avec une session existante arrêtée et l’action **+ Nouveau terminal**. Le parcours **Ports locaux** a ouvert la vue Ports. Aucun nouveau processus PowerShell n’a été lancé.
- Les vues Terminal et Ports ont été refermées après l’observation; le dock Navigateur a été rétabli. Dans le même bundle, l’en-tête d’onglets partagé est visible avec Terminal sélectionné et absent avec Navigateur sélectionné. Le lien probable avec la surface CEF reste une inférence.
- Le bundle a compilé avec cinq avertissements dead_code préexistants dans Flow/Terminal; aucun test n’a été exécuté.

