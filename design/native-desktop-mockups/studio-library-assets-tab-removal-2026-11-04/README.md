# Retrait de l’onglet Assets de la Bibliothèque

**Statut au 4 novembre 2026 : retrait appliqué au code source; aucune compilation ni capture post-code n’a été faite.**

## Tâche et portée

Depuis **Studio de montage → Montage vidéo**, ouvrir **Bibliothèque**, puis retrouver les compositions enregistrées, les médias de la composition ou les rendus. La capture du 4 novembre montre les trois mêmes fichiers dans **Médias** et dans **Bibliothèque → Assets**. L’utilisateur doit pouvoir gérer ces sources dans **Médias** sans le second accès dans la Bibliothèque.

Le changement retire seulement l’entrée **Assets** de la rangée de la Bibliothèque. **Compositions** reste l’accès aux montages du projet; **Rendus** garde la liste des rendus. Le panneau **Médias** conserve l’import, l’aperçu, l’état de chemin et la gestion des sources.

## Comparaison capture–code

- La capture utilisateur `baseline/user-capture.png` montre **Médias** à gauche avec trois sources, puis le tiroir Bibliothèque avec **Compositions / Assets / Rendus** et les mêmes trois noms sous « MÉDIAS DE LA COMPOSITION ».
- Le statut Desktop observé indique `editing-studio`, `montage_video`, un viewport de 1920 × 1028 points et `pixels_per_point = 1`. Le fichier de capture fourni mesure 1919 × 1029 px; l’identité du binaire de cette capture n’a pas été reliée à l’arbre source.
- Le panneau gauche appelle `composition_assets_panel_ui` dans `src/app/editing_studio_composition_ui.rs`; l’adaptateur `assets_tab` du tiroir appelle le même composant dans `src/app/editing_studio_editor_ui.rs`. Les deux lisent `CompositionEditorState.active.assets` et proposent les mêmes actions d’import, aperçu et gestion. Le paramètre de présentation ne change que le libellé et la disposition du panneau/menu.
- **Compositions** et **Rendus** ont des contenus propres et restent disponibles. Les autres usages du mot **Assets** (notamment filtre de surface et galeries de projet) sont hors portée.
- `EditingStudioLibraryTab` est un état d’interface en mémoire, sans sérialisation : le retrait de sa variante ne demande pas de migration.

## Maquette ciblée

![Rangée de la Bibliothèque après retrait d’Assets](mockup/library-tabs-without-assets.png)

Cette image est un recadrage de 930 × 54 px de la capture utilisateur; le statut Desktop observé indiquait `pixels_per_point = 1`. Elle montre **Compositions** sélectionné, qui est l’état par défaut de `EditingStudioLibraryTab`, et **Rendus** déplacé à sa suite. Le contenu inférieur n’est pas dessiné : il dépend du projet actif et le changement ne modifie ni les données ni les panneaux restants.

## Spécification pré-code

- Dans la rangée de la Bibliothèque, supprimer le bouton **Assets**; rapprocher **Rendus** de **Compositions** dans l’ordre existant.
- Supprimer la variante d’état devenue inutilisée, sa branche du `match` et l’adaptateur `assets_tab`.
- Conserver l’état par défaut **Compositions**, le filtre de recherche des compositions et des rendus, ainsi que les actions des deux onglets restants.
- Conserver intégralement `composition_assets_panel_ui` et l’onglet **Médias**. Le parcours de récupération d’une source reste **Montage vidéo → Médias**.
- Aucun autre contrôle, contenu, modèle de média, stockage ou projet ne change.

## Implémentation et audit du code

`EditingStudioLibraryTab::Assets`, son bouton, sa branche de sélection et l’adaptateur `assets_tab` ont été retirés. `composition_assets_panel_ui` reste dans le panneau **Médias**, qui conserve les mêmes médias et opérations. Le contexte graphique du panneau Bibliothèque est conservé pour le rendu et l’aperçu des onglets restants. **Compositions** et **Rendus** restent dans le même ordre.

La revue source confirme que l’état par défaut est **Compositions**, le `match` couvre les deux variantes restantes et aucune sérialisation de l’état UI ne nécessite de migration. Les occurrences **Assets** des autres modules ne sont pas visées.

## Revue visuelle

**Conforme aux éléments examinés :** le recadrage conserve l’apparence des onglets existants, retire la sélection **Assets**, garde **Compositions** sélectionné par défaut et rapproche **Rendus** à la même place que l’ancien deuxième onglet. Le code utilise toujours le même helper `library_tab` et ne change ni le style ni l’interaction des entrées restantes.

**Non vérifié :** disposition du bundle après recompilation, rendu dans la fenêtre utilisateur, focus clavier et clic dans un binaire mis à jour.

## Limites de preuve

La maquette montre uniquement le contrôle modifié. Le statut Desktop confirme le Studio actif mais la commande `snapshot` a retourné un reçu non confirmé; elle n’a pas été relancée. La capture utilisateur reste la baseline visuelle. Aucun build, test ni capture post-code n’est revendiqué. La fenêtre ouverte continue d’afficher son binaire existant jusqu’à ce qu’un nouveau bundle soit compilé et lancé.
