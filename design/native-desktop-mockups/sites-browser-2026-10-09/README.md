# Navigateur — composant unique — 9 octobre 2026

## Comparaison du code et des captures

Périmètre : panneau **Navigateur** du shell natif, sans refonte globale. Captures utilisateur `codex-clipboard-2d29d8b4-9cb1-4806-9648-e1699ac96115.png` et `codex-clipboard-ad21e0f2-637b-4df7-86a0-c0b18277301c.png`, sous `C:/Users/kevin/AppData/Local/Temp/`. Le processus Desktop courant utilise le binaire compilé avec le prototype enfant Chrome. Les libellés et états correspondent à `src/sites.rs::compact_browser_ui`, `src/sites/flow_browser/ui.rs` et au panneau navigateur du shell. Les boutons média désactivés correspondent au mode de connexion sans CDP. Le titre du projet vient de la capture : ce travail ne modifie pas son identité.

La capture montre les commandes natives et, une seconde fois, les onglets, l'adresse, les favoris et les boutons de fenêtre Chrome. Ce second ensemble appartient au client Chrome que `embed.rs` déplaçait avec `SetParent`; ce n'est pas un composant de page. Les grandes marges grises et le décalage sont visibles. Le clavier et le copier-coller cassés sont rapportés par l'utilisateur, sans observation automatisée de la saisie.

## Maquette et revue

[browser-single-surface.png](browser-single-surface.png) est une **proposition**, pas une capture du nouveau moteur. Elle conserve : cadre Windows, menus, onglets natifs, rail, **Navigateur intégré**, **Favoris**, **Google Flow**, étoile, **Gérer**, **Ouvrir**, précédent/suivant/recharger, adresse, **Aller**, **Activer les médias**, **Connexion Google**, **Sélectionner les médias**, **Importer (0)**, projet cible et statut. La comparaison image/code/capture ne relève pas de commande native inventée ou omise. Les pictogrammes de navigation restent ceux du code, même si leur dessin généré n'est pas une source d'icônes à recopier.

Changement intentionnel : supprimer tout le cadre Chrome et les marges intermédiaires; le document du site commence au bord supérieur de la zone allouée et occupe tout son rectangle. L'image générée est mise à l'échelle; les coordonnées du code restent calculées depuis le rectangle egui, pas copiées depuis la maquette. Le contenu Flow et son avatar ne prouvent aucune connexion CEF; ils illustrent le document du site et peuvent différer de sa page réelle.

## Spécification d'implémentation

- Conserver une seule adresse et un seul ensemble de commandes : ceux de Track Content.
- Créer un navigateur via l'API CEF **Chrome style + SetAsChild**. Aucun rattachement d'une fenêtre Chrome existante, recadrage de sa barre ni transfert de cookies Chrome.
- CEF crée sa BrowserView sans toolbar Chrome; le parent natif et les bornes sont transmis à sa création.
- Le clavier, l'IME, les commandes d'édition et les menus contextuels suivent le composant CEF. Ne pas remplacer la frappe par des scripts JavaScript ni intercepter le presse-papiers.
- Recalculer les bornes sur changement de panneau, redimensionnement et DPI; cacher la page lors des menus/docks qui la recouvrent.
- Les commandes de connexion/médias conservent leurs modes explicites et le profil CEF persistant. Les imports gardent le projet actif de la GUI, leur reçu et leur révision.
- Les erreurs de moteur ne doivent pas déclencher silencieusement Chrome externe.
- Le runtime conserve le sandbox Chromium; un runtime manquant doit être signalé.

La maquette est prête comme spécification de disposition. La fidélité du nouveau rendu natif, la frappe, le collage, la connexion Google et l'import Flow restent à constater après compilation.
