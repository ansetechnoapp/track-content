# Accès permanent à Terminal et Ports — 19 octobre 2026

## Itération suivante — liste complète du « + » — 19 octobre 2026

**Demande :** le menu global était limité; reprendre la liste entière visible dans la capture utilisateur, y compris l’ouverture d’image ou de vidéo.

![Mockup pré-code du menu global complet](mockup-full-plus-menu.png)

Le processus ouvert a été capturé avant modification à 1920 × 1028. Le menu interne du panneau montre les six vues **Agents**, **Navigateur intégré**, **Terminal**, **Journal**, **Ports**, **Sortie**, puis **Nouveau terminal** et **Ouvrir une image ou une vidéo…**. Le menu global montre encore **Terminal**, **Ports locaux** et **Nouveau terminal PowerShell**. La maquette garde la barre native visible, remplace le corps métier par des surfaces synthétiques et place ces huit actions sous le bouton global.

La [spécification](full-menu-spec.md) relie chaque ligne à l’action existante.

**Résultat post-build :** le bundle de diagnostic `43de4775dc26b7f45428e3a38ad65ad49a264f27dc8cc928a1718ccbbeb0ebb3` affiche la liste complète dans le menu global. La [capture native recadrée](post-build-full-plus-menu.png) montre le bouton et les huit entrées réelles; le contenu du projet est omis. Le raccourci Windows pointe vers ce bundle.

![Capture native post-build du bouton global et de sa liste complète](post-build-full-plus-menu.png)

Le build et le statut des avertissements figurent dans la [spécification](full-menu-spec.md). Aucun terminal n’a été démarré et le sélecteur de fichier n’a pas été ouvert pendant la revue. Le pont des scripts agents a signalé une indisponibilité après le redémarrage; ce diagnostic est distinct de l’ajout du menu.

---

![Maquette pré-code du bouton plus dans la barre supérieure](mockup-open-menu.png)

![Capture post-build anonymisée du menu réel](post-build-plus-menu.png)

**Écran et état :** Studio de montage, Navigateur visible dans le dock droit, menu du nouveau bouton ouvert.  
**Viewport :** 1280 × 820 px, même taille que la capture native de référence.  
**Statut :** implémenté dans le bundle de diagnostic c36fc5e6553154a190108f9e5f2f6fba54579797ccf0b59e5e9e64e10128d5bf et vérifié visuellement à 1280 × 820.

## Comparaison pré-code avec l’interface et le code

- La capture utilisateur montre Studio de montage avec le Navigateur dans le dock droit. Elle ne montre pas le rail d’onglets du panneau partagé ni son bouton « + ».
- Une capture native du bundle de diagnostic 65d8dd49a7b65a0810c85cbd487d8a7a28bb41c76d6eb12ec4c853c03100db2c, publié depuis le dépôt courant et ouvert à 1280 × 820, confirme le même état : la barre supérieure montre Navigateur, Contexte actif, les deux icônes de dock et le sélecteur Studio; aucun « + » n’est visible.
- Le code courant possède pourtant un bouton « + » dans l’en-tête partagé de app/work_panel_ui.rs::work_panel_contents. La capture ne montre pas cet en-tête. Cet écart de rendu reste à diagnostiquer; la nouvelle entrée de barre supérieure donne un accès direct sans dépendre de cet en-tête.
- app/shell_ui.rs::top_toolbar ne contient pas encore d’entrée Terminal/Ports. choose_right_panel_tab active le panneau partagé; Terminal et Ports sont déjà des onglets pris en charge. Le Terminal expose aussi « + Nouveau terminal », qui crée une session PowerShell.

La maquette pré-code reprend la barre supérieure depuis la capture native; son corps est synthétique. La capture post-build conserve le bandeau et le menu réellement ouverts, puis remplace le contenu métier sous le bandeau pour ne pas dupliquer le projet actif.

## Résultat post-build

- Le bundle final montre le nouveau « + » dans la barre supérieure, entre Contexte actif et le dock droit. Son menu réel contient **Terminal**, **Ports locaux** et **Nouveau terminal PowerShell**.
- Le clic sur **Terminal** affiche la vue Terminal et son action **+ Nouveau terminal**; le clic sur **Ports locaux** ouvre la vue Ports. Les onglets de vérification ont ensuite été fermés et l’onglet Navigateur rétabli.
- Dans le même bundle, l’en-tête d’onglets partagé apparaît lorsque Terminal est actif, mais pas avec Navigateur. Le recouvrement par la surface CEF est une hypothèse, pas un mécanisme confirmé.
- Aucune nouvelle session PowerShell n’a été démarrée.

## Fichiers

- implementation-spec.md décrit les libellés, les actions et les états à préserver.
- render_mockup.py compose la maquette pré-code à partir d’une capture locale.
- render_postbuild_sanitized.py anonymise le corps métier de la capture native post-build.
- mockup-open-menu.png montre la proposition pré-code.
- post-build-plus-menu.png montre le menu réel du bundle final.

