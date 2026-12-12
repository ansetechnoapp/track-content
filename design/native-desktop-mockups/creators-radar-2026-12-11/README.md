# Hub Créateurs — proposition UI v2 — 11 décembre 2026

## Scénario et statut des preuves

Depuis **Nouvelle production**, l’utilisateur ouvre **Hub Créateurs & Veille**, suit une chaîne par handle ou URL, synchronise ses vidéos, repère un outlier, puis ouvre son lecteur et choisit **Lancer une production**. La récupération en cas d’erreur reste sur la vue et conserve les saisies.

- **Code vérifié :** `resources/ui-v2/src/components/production/ProductionScreen.svelte` possède les quatre étapes `Profil`, `Brief et sources`, `Plan`, `Revue humaine`; `production.svelte.ts` possède les recettes, le brief et `setStage(1)`. `workspaceHub.svelte.ts` expose la chaîne et son ADN. La capture baseline a été prise sur le build UI v2 courant, WebView2, fenêtre 1360 × 860, route Production, étape `Profil`; son état initial vide de recettes est conservé sans le remplir de contenu produit fictif.
- **Proposition :** les images [Hub](./creators-radar-hub.png), [Découverte](./creators-radar-discovery.png) et [Lecteur](./creators-radar-player.png) montrent des libellés et données explicitement synthétiques. Elles ne prouvent aucun parcours utilisateur ni appel fonctionnel.
- **État :** composition comparée à la capture baseline et au contrat LOT N2. Le lecteur est une variante d’état de la même page; aucun écran de navigation supplémentaire n’est proposé.

## Comparaison code ↔ capture baseline

La capture baseline montre le shell UI v2 réel : barre d’application et onglets de fenêtre, navigation latérale `ATELIERS AGENTS` / `OUTILS COPILOTE`, destination `Nouvelle production`, titre `Choisir une recette et préparer son plan`, projet actif, les quatre étapes et la table de profils vide. Le code `ProductionScreen.svelte` confirme ces éléments et le rendu conditionnel de l’étape 01. Les trois états de maquette utilisent cette capture comme fond inchangé et remplacent uniquement la zone de contenu de Production; ils gardent donc le shell et la navigation existants au lieu de proposer une sidebar concurrente. Le libellé de projet réel est masqué par `Projet actif · Exemple synthétique` afin de ne pas associer les données de démonstration au projet affiché dans la capture.

La première composition utilisait par erreur une navigation `VUES DU STUDIO` qui ne correspondait pas au build capturé. Cette divergence a été détectée par comparaison directe avant l’implémentation Svelte; les trois images ont été corrigées, puis revues à 1360 × 860. Dans la proposition corrigée, chaque contrôle de shell visible correspond au baseline; la barre segmentée est ajoutée dans le contenu de Production et ne change ni la Sidebar ni les quatre étapes de l’atelier.

## Contrat exact de la proposition

- **Navigation segmentée :** `Hub Créateurs & Veille` / `Atelier de production`; l’atelier reste le choix initial. Le changement de segment ne crée pas de destination Sidebar.
- **Contexte de niche :** nom, sujet, nombre de créateurs suivis, bouton `Synchroniser`, statut `Clé YouTube Data API v3` ouvrant la gestion de clé.
- **Actions rapides :** `+ Suivre une chaîne (@handle ou URL)` et `+ Coller une URL vidéo`; les erreurs et confirmations restent proches des champs.
- **Onglets :** `Suivis`, `Ça cartonne`, `Découverte`, `À creuser`; filtre créateur et `Inclure les Shorts` désactivé par défaut. La découverte utilise le sujet de niche comme requête initiale.
- **État Découverte :** la troisième image montre le champ de recherche prérempli par le sujet de niche, `Rechercher des outsiders`, et les ratios de découverte; elle conserve le même shell et la même page.
- **Cartes :** miniature 16:9, titre, chaîne, vues, durée, outlier/découverte, indices de sponsor, `Regarder`, triage `À creuser` et `Produire`. Les exemples des mockups sont synthétiques.
- **Lecteur :** modal 16:9 sans suggestions, actions `Marquer vue`, `À creuser`, `Lancer une production`, notes, description dépliable et formulaire complet de pattern horodaté. Secours `Ouvrir dans le Navigateur intégré`.
- **Pont de production :** recette ADN active si disponible, brief structuré, étape 02, fermeture du lecteur et toast de succès. `Escape` ferme le lecteur avant les overlays inférieurs.
- **CEF :** lecteur modal traité comme overlay occlusif dans Navigator et HyperFrames, dans les dérivations et les effets de resynchronisation du viewport.

## Direction visuelle et interaction

Réutiliser exclusivement les variables déjà définies dans `resources/ui-v2/src/styles/tokens.css` : surfaces, texte, accent, séparateurs, statuts, rayons et ombres. Les deux états respectent l’inset symétrique gauche/droite du shell; les espacements de page restent à l’intérieur de la zone disponible. La hiérarchie priorise le contexte de niche, la recherche/triage, puis les actions secondaires. Les badges d’état combinent libellé et couleur.

Le modal garde le focus dans ses champs/actions; `Escape` le ferme, les actions principales restent accessibles au clavier, et les notes sont explicitement enregistrées via la mutation vidéo existante. Pas de nouvelle animation proposée : l’ouverture/fermeture immédiate conserve le focus et évite de retarder le travail.

## Revue de la maquette

À 1360 × 860, la grille présente deux colonnes sans masquer les filtres ni les actions; l’état Découverte garde la recherche visible; le modal conserve le lecteur, les notes et le formulaire de pattern dans le même contexte. Les textes fonctionnels reprennent ceux de LOT N2; aucun nouveau contrôle métier n’est introduit. Les valeurs d’exemple et le contenu vidéo sont diagnostiques, pas des références réelles. Le contraste, le focus clavier, les tailles de cibles et le redimensionnement de fenêtre restent à vérifier en UI native après implémentation.

