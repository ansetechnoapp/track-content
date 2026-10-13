# Spécification — menu de projet du Studio

## Problème observé

Le sélecteur s’ouvre sous « PROJET ACTIF », puis le lecteur noir masque les options qui descendent dans son rectangle. Le défaut est visible dans les captures d’état vide, sans rendu sélectionné.

## Cause du rendu

Le lecteur du Studio est un contrôle WebView2 enfant. Windows le compose au-dessus du dessin egui de la fenêtre hôte; le popup ComboBox reste dessiné dans egui et ne peut pas passer devant ce contrôle natif.

## Comportement attendu

- Ne pas créer ni afficher le WebView2 tant qu’aucune version vidéo n’est sélectionnée.
- Masquer temporairement le contrôle natif pendant que le popup du sélecteur de projet est ouvert; le réafficher lorsque le menu se ferme.
- Conserver le lecteur et ses contrôles quand une version est chargée et qu’aucun popup ne recouvre sa zone.
- Garder le texte d’état vide dessiné par egui visible au centre du lecteur vide.

## Validation

La capture après build ouvre réellement le ComboBox dans un profil de diagnostic isolé avec plusieurs projets synthétiques. La fixture n’importe aucun média et ne crée ni plan ni décision agent. Le texte vide du lecteur et la liste entière restent visibles ensemble.
