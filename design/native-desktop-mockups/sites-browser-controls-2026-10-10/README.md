# Dock Navigateur — commandes médias près de « Aller » — 10 octobre 2026

## Écran et preuves

- Écran ciblé : dock natif **Navigateur**, onglet Navigateur ouvert, profil Google Flow en mode médias contrôlé.
- Capture de référence fournie par l’utilisateur : `C:\Users\kevin\AppData\Local\Temp\codex-clipboard-4c36c6eb-2dde-423e-b02e-dcffcd87f8c0.png`, 1919 × 1024, enregistrée le 10 octobre à 16:40:36.
- Le binaire de diagnostic natif présent dans le dépôt date de 16:36:13 le même jour. La capture montre les libellés et l’ordre actuellement déclarés par `src/sites/flow_browser/ui.rs` et `src/sites.rs::compact_browser_ui`.
- La capture a des flèches d’annotation sur la zone des commandes; la composition ci-dessous les retire. Le contenu Google Flow reste celui de la capture, réorganisé vers le haut après le déplacement.
- Pour conserver le viewport de 1919 × 1024, la composition étire verticalement d’environ 6 % le contenu Flow sous la barre. Cela illustre la surface libérée; ce redimensionnement n’est pas un comportement proposé pour le site.

## Maquette

![Proposition du dock Navigateur avec les commandes médias accolées à Aller](browser-controls-next-to-go.png)

**État représenté :** média sélectionné : 0, bouton « Importer (0) » désactivé, projet cible présent, session du navigateur contrôlée. L’illustration est une composition déterministe de la capture utilisateur; elle propose la disposition, ce n’est pas une capture du build modifié.

## État après implémentation

Le dock compact applique cette disposition dans `src/sites.rs::compact_browser_ui` et `src/sites/flow_browser/ui.rs`. À partir de 520 points egui disponibles, les boutons médias sont intégrés à la ligne d’adresse; sous ce seuil, ils restent groupés sur la rangée suivante. Le bouton de reconnexion reste sur l’écran complet Sites et médias.

L’audit a détecté puis corrigé un défaut de hauteur : sans son conteneur de ligne egui, la barre d’adresse prenait toute la hauteur restante et réduisait le viewport CEF à 1 px. Un test de régression contrôle maintenant la hauteur du viewport aux largeurs 260, 520 et 840 points. Les tests du dock couvrent aussi la largeur stable au repos, les adresses longues, le glisser et la largeur conservée au relâchement.

### Preuve native après modification

![Capture réelle de la fenêtre native reconstruite : Aller, Sélectionner les médias et Importer sont sur la même ligne](live-dock-initial.png)

La capture vient d’un run natif de `--gui-dock-resize-check`, avec le vrai shell egui et le vrai composant CEF contrôlé affichant une page loopback locale. Elle montre **Aller → Sélectionner les médias → Importer (0)**; le bouton **Connexion Google** n’est plus dans le dock. Le profil est isolé sous `work/`, sans compte Google. Les commandes médias sont désactivées dans cette capture parce qu’aucun projet de test n’est configuré; la capture vérifie le rendu et la disposition, pas la connexion ni l’import.

![Même fenêtre après 240 mouvements continus de redimensionnement; le contenu CEF reste visible](live-dock-after-resize.png)

Le [rapport natif](../../../work/gui-diagnostics/flow-controls-20261010-4/report.json) donne `success: true`, les largeurs 800 → 500 → 720, 240 mouvements continus, `painted: true` et zéro frame hors panneau. Le viewport CEF a gardé une hauteur de 600 à 684 px pendant ces états.

### Spécification de disposition

- Garder le champ d’adresse puis « Aller » sur la même ligne.
- À la suite de « Aller », placer « Sélectionner les médias » puis « Importer (N) ».
- Supprimer le bouton visible « Connexion Google » du dock.
- Quand la largeur disponible descend sous 520 points egui, garder l’adresse et « Aller » sur leur rangée puis placer les actions médias sur la rangée suivante. Au-dessus de ce seuil, le champ d’adresse prend l’espace restant après les trois boutons.
- Conserver le projet cible, les explications de sélection et d’import, le compteur, et les états désactivé/chargement existants.

### Correspondance commandes/actions

| Contrôle | Action conservée |
|---|---|
| Aller | Navigue vers l’adresse saisie, y compris Entrée depuis le champ |
| Sélectionner les médias / Terminer la sélection | Démarre ou termine le sélecteur Flow existant |
| Importer (N) | Importe les médias sélectionnés vers le projet cible |

La maquette ne modifie pas la navigation Flow, le profil CEF, le sélecteur, les imports ni leurs états. Le retrait demandé concerne le contrôle « Connexion Google » dans ce dock.
