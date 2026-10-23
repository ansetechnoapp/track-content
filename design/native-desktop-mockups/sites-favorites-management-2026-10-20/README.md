# Gestion des sites favoris — Sites et médias — 20 octobre 2026

Cette proposition répond à la demande utilisateur d’afficher sur **Sites et médias** la liste des sites utilisés souvent. Le cadrage reste limité à cette page.

## Éléments de preuve

- [`baseline-user-capture.png`](baseline-user-capture.png) est la capture fournie avec la demande. Elle montre le panneau **Recherche de médias** à gauche et **Tâches** à droite; l’espace sous la recherche est libre.
- `src/sites.rs` déclare cinq raccourcis initiaux : **Meta AI**, **Google Flow**, **Google Vids**, **Pexels** et **Pixabay**.
- Le profil CEF local contient actuellement ces cinq favoris et les URL correspondent aux raccourcis déclarés.
- [`implementation-spec.md`](implementation-spec.md) précise les actions, les états et l’usage du gestionnaire Chromium existant.
- [`proposal.png`](proposal.png) est un montage déterministe sur la capture utilisateur pour montrer l’emplacement de la nouvelle carte et ses libellés exacts. Il s’agit d’une proposition, pas d’une capture post-implémentation.
- [`post-build-synthetic-routed/sites-favorites-1919x1018.png`](post-build-synthetic-routed/sites-favorites-1919x1018.png) est le framebuffer egui du dernier build diagnostique, exécuté avec un profil temporaire isolé contenant les cinq favoris. Il confirme la liste et la disposition à 1919 × 1018. Le fixture n’a pas de projet actif; il montre donc l’avertissement de projet, Meta AI par défaut et aucune tâche. Il ne remplace pas la capture utilisateur ni ne valide l’affichage physique de l’enfant CEF.

## Mise à jour — dossier Chromium et ajout natif — 20 octobre 2026

La demande suivante précise que la carte doit suivre uniquement **Autres favoris → site content** et offrir l’ajout d’une URL depuis le natif. Cette décision remplace la lecture globale en lecture seule décrite ci-dessous. La persistance reste dans Chromium : le natif délègue la création à `chrome.bookmarks`, puis relit le profil CEF.

- [`folder-and-add-implementation-spec.md`](folder-and-add-implementation-spec.md) consigne les libellés, états et actions de cette mise à jour.
- [`proposal-folder-setup.png`](proposal-folder-setup.png) montre le profil observé avant la reprise : le dossier historique `Track Content` contient cinq favoris dans la barre de favoris, et **Autres favoris** ne contient aucun dossier.
- [`proposal-site-content.png`](proposal-site-content.png) montre les cinq favoris après leur reprise dans le dossier cible. [`proposal-add-url.png`](proposal-add-url.png) montre le formulaire ouvert.
- [`render_site_content_proposals.py`](render_site_content_proposals.py) produit ces propositions à partir du framebuffer diagnostique synthétique. Ce sont des propositions d’interface, pas des captures post-implémentation.
- [`post-build-synthetic-routed/sites-favorites-site-content-protocol5-r2-20261020.png`](post-build-synthetic-routed/sites-favorites-site-content-protocol5-r2-20261020.png) est la capture egui post-implémentation à 1919 × 1018. Elle montre cinq URL synthétiques filtrées dans `other/site content`, la nouvelle commande **Ajouter une URL** et l’accès au gestionnaire. Le bundle de capture contient un helper CEF protocole 5 sous `target/agent-updates`; aucune page CEF n’est rendue dans ce PNG.

À la première ouverture du gestionnaire ou au premier ajout, le code Chromium déplacera et renommera l’ancien dossier `Track Content` vers **Autres favoris → site content**, en gardant les favoris existants; si le dossier cible existe déjà, il y réunira les enfants de l’ancien dossier. Sans dossier historique, il créera `site content` sous **Autres favoris**.

## Décision

La carte **Sites favoris** apparaît sous **Recherche de médias** dans la colonne gauche. Elle affiche uniquement le contenu de **Autres favoris → site content**; **Ouvrir** bascule vers le Navigateur CEF et **Gérer les favoris** ouvre le gestionnaire Chromium. **Ajouter une URL** valide le nom et l’adresse, puis délègue la création à Chromium. Renommage, déplacement et suppression restent dans le gestionnaire; le profil Chromium reste l’unique stockage des favoris.

La référence UI/UX et la consigne native ont été mises à jour avec les deux décisions du 20 octobre 2026. La lecture globale en lecture seule décrite au début de ce dossier est l’état antérieur. Le bundle diagnostique isolé r2 n’est pas activé : son identifiant est `e2cf87e59f574284e7f0d414c615c1ae7ec47002b142ea0f8af4877ba351e58f` et le SHA-256 de son exécutable est `2356efa6079fc8e91aff75f84ea80e4ed167cfa227d7e5dad39fc5d137d2998a`. L’essai de remplacement du runtime source a échoué avec `EPERM`, car son helper est chargé par des sessions CEF actives; le helper isolé protocole 5 est conservé pour la capture et le runtime source reste au protocole 4.
