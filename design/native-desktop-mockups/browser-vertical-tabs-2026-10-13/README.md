# Onglets verticaux du Navigateur intégré

Maquette préparée avant l’implémentation UI à partir de la capture du panneau Sites postérieure aux changements locaux des favoris CEF :

- `../sites-native-bookmarks-2026-10-13/post-build-2026-10-13/sites-bookmarks-dock.png`
- `browser-vertical-tabs-compact.png` : dock droit sous le seuil de 560 points, rail compact.
- `browser-vertical-tabs-wide.png` : dock droit à 560 points ou plus, liste de titres.

Les libellés de pages et le viewport de page sont synthétiques. La capture de référence montre le panneau avant l’ajout des onglets et le viewport CEF n’était pas initialisé; ces images décrivent la disposition prévue, elles ne prouvent pas l’ouverture ni le fonctionnement du CEF.

## Comparaison au code et à la capture

Le code actuel de `Workspace::compact_browser_ui` place déjà Favoris, Ouvrir, les commandes de navigation, l’adresse et Flow au-dessus du viewport. La capture `sites-bookmarks-dock.png` confirme cet ordre, le thème clair, le fond du viewport et la largeur courante du dock droit (environ 500 px). La maquette conserve ces contrôles et limite le changement à la zone de page : rail de 44 px sous le seuil, liste de 180 px à partir du seuil, puis page active dans l’espace restant.

Le seuil s’applique à la largeur intérieure disponible du navigateur, comme pour la liste verticale du Terminal. Les titres sont conservés à partir de 560 points; la variante large donne assez de place au texte et à la fermeture. Le rail compact numérote les pages selon leur ordre d’ouverture, avec un bouton `+` en haut et une commande de fermeture par page. La page active est indiquée par le vert déjà utilisé dans l’interface. À 330 points, le rail reste limité à 44 points et le viewport garde le reste de la largeur.

La liste ne déplace ni les commandes Flow ni l’adresse : elle partage seulement le rectangle du viewport sous les commandes existantes. Cette maquette ne représente pas la vue inférieure ni les pixels CEF. Le comportement des pages, la restauration, le verrouillage Flow et les limites des vérifications sont consignés dans la revue post-implémentation ci-dessous.

## Implémentation et vérification post-build

- [Rail compact — 1280 × 820](post-build-2026-10-13/sites-browser-tabs-compact-loopback-1280x820.png) : quatre pages visibles après l’ouverture d’un lien `target="_blank"`; la quatrième, **Popup local**, est sélectionnée et son adresse apparaît dans le champ.
- [Liste large restaurée — 1280 × 820](post-build-2026-10-13/sites-browser-tabs-wide-loopback-1280x820.png) : trois pages loopback restaurées depuis une sauvegarde isolée; la deuxième est sélectionnée.
- [Dernier onglet vierge — 1280 × 820](post-build-2026-10-13/sites-browser-tabs-wide-close-check-1280x820.png) : après fermeture successive des trois pages CEF, le runtime recrée `about:blank`, qui reste seul et actif.

Les essais CEF ont utilisé un profil jetable et un serveur HTTP loopback. Ils ont confirmé l’ordre restauré, l’adresse active, l’ouverture d’une popup comme quatrième page et le retour au dernier onglet vierge. La capture compacte et la capture du dernier onglet gardent une fenêtre Flow synthétique sans projet; les commandes Flow y sont donc indisponibles.

La maquette pré-code est conservée comme trace de la comparaison faite avant l’édition UI. Les captures post-build qualifient la disposition egui; le framebuffer exclut les pixels du HWND enfant CEF, même si le navigateur avait bien créé ses pages. Pour l’audit du HWND réel et les essais de redimensionnement à chaud, voir [l’audit avec captures et limites](resize-audit-2026-10-13/README.md).

Le binaire natif de tests compilé pour l’implémentation du Navigateur a été relancé : 345 réussis, 0 échec et 1 ignoré. La recompilation des sources du harnais de redimensionnement après l’audit est bloquée par une modification Editing Studio en cours; le détail est consigné dans l’audit. Le clic manuel sur `+` et `×`, la saisie clavier et un import Flow avec un vrai projet ne sont pas couverts par ces captures.
