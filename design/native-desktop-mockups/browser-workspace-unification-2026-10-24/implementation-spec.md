# Spécification visuelle — Navigateur et espaces locaux

**Nature :** spécification de l’interface désormais implémentée; elle conserve les limites de qualification en fenêtre ci-dessous.

## Cadre commun

- Fenêtre de référence : `1920 × 1032`; contenu natif redessiné en proportions proches des captures utilisateur.
- Garder la barre de titre minimale du Navigateur, le sélecteur **Espace**, le projet **Une minute pour commencer**, et les couleurs sable/vert/plum du shell.
- Insérer la zone **ESPACES** dans le rail Navigateur existant au-dessus de la navigation des sessions. Dans Outils et HyperFrames, afficher un rail propre avec les mêmes entrées exclusives.
- Garder la navigation globale séparée de la navigation des sessions Web. La ligne **SESSION**, son sélecteur, **Principal**, les sessions nommées et **ONGLETS** apparaissent uniquement dans la vue Navigateur; les vues locales masquent ces contrôles sans supprimer leur état.
- Chaque sélection route vers une surface du même espace Navigateur. Les onglets globaux ne créent plus une destination de premier niveau distincte pour Outils ou HyperFrames.

## Navigateur

**État illustré :** Google ouvert dans la session **Personnel**; projet cible Flow **Une minute pour commencer**.

- Conserver le bandeau plum avec **FLOW**, **PROJET CIBLE**, le titre du projet et **Médias**.
- Conserver la barre Web CEF (retour, avance, actualisation, adresse, favori, profil et menu) et le dossier de favoris **Track Content**.
- Garder dans le rail **SESSION**, `Personnel`, **Principal**, `Recherche B-roll`, `test`, **+ Nouvelle session**, et l’onglet `Google` comme dans la capture fournie.
- La page Google est reconstruite en SVG depuis la capture utilisateur; elle n’est pas issue d’une capture live CEF de ce bundle. Garder visibles `google.com`, `Gmail`, `Images`, **Mode IA**, **Recherche Google**, **J’ai de la chance**, `Èdè Yorùbá` et `Bénin`.

## Outils web

**État illustré :** service local à vérifier, avec l’état d’attente actuel.

- Remplacer le bandeau Flow par les commandes de l’écran Outils : retour, avance, actualisation et **Démarrer ou vérifier /tools**.
- Garder l’aide visible « CDP access : toujours activé. Récupère l’endpoint avec `browser cdp`. »
- Garder la carte d’attente avec **Votre espace de production web** et `Vérifiez le service local pour ouvrir /tools dans cette fenêtre.`
- URL source : `http://127.0.0.1:3100/tools?tool=reuse`. Elle n’est pas affichée dans la maquette, car cet état n’a pas encore chargé le service dans une barre d’adresse.
- Cliquer sur la nouvelle entrée Outils n’est pas représenté comme un lancement automatique; l’action de démarrage actuelle reste explicite.

## HyperFrames Studio

**État illustré :** service hors ligne et espace de projet absent.

- Garder le titre **HyperFrames Studio**, le badge **HORS LIGNE**, les commandes précédent/suivant, actualisation et **Démarrer**.
- Garder la carte et les textes exacts : **HyperFrames Studio est hors ligne**, `Démarre le service local avec le bouton ci-dessus.` et `Ce projet n’a pas encore d’espace HyperFrames. Utilise Démarrer pour le créer.`
- La maquette ne clique pas sur **Démarrer** et ne crée aucun espace.

## Contrat implémenté et qualification restante

La fusion d’accès ne partage pas les profils CEF ni les ponts natifs.

1. Outils et HyperFrames utilisent des processus CEF et des profils persistants dédiés, distincts des sessions Web personnelles.
2. `/tools` garde le contexte projet natif versionné, l’accusé `saved` avant une bascule, ses téléchargements et l’accès CDP actif.
3. HyperFrames garde le port et le dossier canoniques du projet, la création uniquement sur action **Démarrer**, les règles de navigation et son profil dédié.
4. Aucun transfert de cookies, stockage ou historique des profils WebView2 vers CEF n’est défini. Ce point reste une décision de migration des données.
5. WebView2 reste dans le lecteur du Studio de montage. La suppression globale du moteur n’est donc pas réalisée par cette unification.

## Contrôle visuel effectué

- Comparaison des trois PNG avec les captures de référence et les chaînes sources listées dans [`README.md`](./README.md).
- Vérification visuelle : libellés affichés, trois états, sélection latérale, commandes d’en-tête, largeur des cartes, aucun élément tronqué ou action inventée dans les panneaux centraux.
- Les états d’attente des panneaux reprennent les écrans source. Le code de navigation et les adapters CEF compilent; aucune fenêtre post-build ne les a encore qualifiés.
