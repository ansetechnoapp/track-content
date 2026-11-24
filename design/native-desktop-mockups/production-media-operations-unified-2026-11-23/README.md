# Espace de production unifié — 23 novembre 2026

## Maquette finale et état de l’implémentation

La demande réunit **Accueil agents**, **Sites et médias**, et **Opérations et résultats** dans un seul écran. La maquette et l’interface native présentent les trois zones en continu, sans onglet, route ou écran dédié à Sites ou Opérations. Les fonctions du Navigateur restent disponibles comme outil indépendant.

[Maquette large](proposal.png) — composition trois colonnes pour une fenêtre Desktop d’environ **1920 × 1028 points**.  
[Maquette compacte](proposal-compact.png) — même écran à deux colonnes pour une fenêtre d’environ **1280 × 820 points**.

Le contenu écrit dans les captures de l’utilisateur sert d’inventaire visuel et fonctionnel; il ne constitue pas une consigne de conception séparée. Les trois captures ont été données en références à l’outil ImageGen intégré, puis la maquette a été corrigée d’après les captures live du Desktop.

## Preuves examinées

La fenêtre Desktop live a été capturée le 23 novembre 2026 à **1920 × 1028 points**, `pixels_per_point = 1`. Les PNG sont des captures framebuffer de la session native en cours; ils ne prouvent pas le fonctionnement des contrôles.

| Zone | Capture live | Résumé code–capture |
|---|---|---|
| Accueil agents | `C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/18b9b340ea82c534577afb608d152739dda1bf8c6cd519ebf66cbeb7767f7b8e.png` — SHA-256 `FF32C2C061AF3B8723BDF00808C72352B1AD0368D0A7906E9BB36C9988A2EEFF` | `home_dashboard_ui.rs` et la capture concordent : projet actif, **0** plan récent, **67** exécutions, **0** actives, **5** à reprendre, exécutions récentes et reprises vocales. |
| Opérations et résultats | `C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/649ac727a5c9f213e055a2f0261f34b2b7f5395e53cf5f0e8d75c5db9d1f2b66.png` — SHA-256 `2A4B7EF1D856304F4C4F1C393F2F5A51877EC03257FA82A76A65B37D07148F37` | `history_screen_ui.rs` et la capture concordent : portée active, recherche, filtres Source/Statut, **196** enregistrements, Journal et Inspecteur vide faute de sélection. |
| Sites et médias | `C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/683e9b9b1092f53a56a27c6cd39631e764739fe3b4ee5acabd1c78dad2532a30.png` — SHA-256 `C5B908469F10F54A3294ED0AC834702F4A4E91C0C9D2ED1DFA61096C3DDFA7BD` | `sites.rs` et `sites/favorites_panel.rs` couvrent les tâches et favoris. La capture live est partiellement défilée; la capture fournie par l’utilisateur montre le haut avec Meta AI, les explications du Navigateur et les commandes favoris. |

**Écart de données à conserver visible :** l’image Sites fournie par l’utilisateur montre des recherches terminées à **5** et **12** résultats. L’état live plus récent montre une recherche échouée, une recherche photo terminée à **8** résultats et une recherche vidéo terminée à **8** résultats. La maquette retient cet état live plus récent. Les nombres sont des états observés, pas des valeurs fixes du produit.

## Spécification d’écran

### Hiérarchie et disposition large

Pour une fenêtre de référence de **1920 × 1028 points** :

1. Garder la barre Windows, les menus, le sélecteur de projet et les onglets **Studio de montage**, **Accueil agents**, **Navigateur** et **+**. Le rail conserve **Accueil**, **Projets**, **Nouvelle production** et **Paramètres**; les icônes et raccourcis Sites/Opérations n’y figurent plus.
2. En tête de contenu, montrer **Espace de production des agents**, le projet actif avec `projectId` et `draftId CapCut`, et l’action principale **Créer un plan agent**.
3. Aligner quatre tuiles compactes : **Plans récents**, **Exécutions**, **Actives**, **À reprendre**.
4. Utiliser trois zones permanentes, avec des largeurs de départ d’environ **24 % Agents / 24 % Sites et médias / 52 % Opérations et résultats**. Le Journal et l’Inspecteur restent côte à côte lorsque leur zone est assez large.

Les panneaux ont des en-têtes cohérents et des listes à défilement local. Le projet actif reste visible une fois; les détails longs et les identifiants complets restent dans l’Inspecteur plutôt que de forcer la largeur des cartes.

### Placement et actions conservés

| Zone | Contenu et contrôles | Interaction à conserver |
|---|---|---|
| Agents | **Projets**, **Voir les exécutions**, **Actualiser le suivi**; indicateurs 0/67/0/5; **Plan et tâches**; **Exécutions récentes** avec **Détails**; **Échecs et validations à reprendre** avec **Consulter tous les résultats**. | **Créer un plan agent** ouvre le flux actuel. **Projets** garde sa destination. Pour l’écran unifié, **Voir les exécutions** et **Consulter tous les résultats** deviennent des liens de positionnement vers le Journal intégré au lieu de quitter la page; ce remappage est une proposition liée à la demande d’un écran unique. |
| Sites et médias | Choix du **Fournisseur d’agent** (état Meta AI), note de disponibilité du Navigateur; carte **Sites favoris** avec **Ajouter une URL** et **Gérer les favoris**; liste **Tâches** montrant identifiant, statut, message, nombre de résultats et une action **Télécharger l’original** par média visible. | L’ajout et la gestion restent délégués au Navigateur/Chromium comme aujourd’hui. **Pause**, **Reprendre** et **Annuler** restent conditionnels aux états de tâche existants. Le téléchargement conserve le lien avec le `request_id` source et le `media_id`. Les contrôles de recherche disponibles dépendent du fournisseur choisi; aucune recherche Meta AI n’est activée par la maquette. |
| Opérations et résultats | **Actualiser**; **Portée des données**; recherche; filtres **Source** et **Statut**; compteur; **Journal** sélectionnable; **Inspecteur** contigu. | La sélection d’une entrée remplit l’Inspecteur sans perdre la ligne sélectionnée lors du défilement. Ses commandes restent conditionnelles au type : ouvrir un plan, consulter/copier les journaux ou sorties JSON, et copier, enregistrer, ouvrir, afficher ou prévisualiser un artefact pris en charge. **Actualiser** garde la portée du journal; **Actualiser le suivi** ne devient pas un faux rafraîchissement global. |

Les tâches médias et les enregistrements du Journal gardent leur source et leur libellé propres. Ne pas fusionner ni dédupliquer deux entrées sur leur seule ressemblance; un lien entre elles exige une identité de requête vérifiée.

Les accès **Voir les exécutions**, **Consulter tous les résultats** et les commandes historiques pointent maintenant vers les zones intégrées. Les anciennes clés `sites` et `history` restent acceptées comme alias de compatibilité et conduisent à **Accueil agents**.

## Tokens et composants réutilisables

Réutiliser le thème clair Desktop, sans introduire de palette concurrente : `window_fill` pour les surfaces blanches, `faint_bg_color` pour les états vides, `widgets.noninteractive.bg_stroke` pour les séparateurs, et les rôles `accent`, `success` et `error` de `ui_theme`. Les couleurs exactes et leurs contrastes ne sont pas remesurés ici.

| Composant | Implémentation / règle |
|---|---|
| `ProjectContextBanner` / `MetricTile` | Bandeau projet et indicateurs conservés dans `home_dashboard_ui.rs`. |
| `home_agents_panel` | Réunit Plan et tâches, Exécutions récentes et reprises dans la page Accueil. |
| `home_sites_panel` / `SitesWorkspace::unified_panel_ui` | Réutilise la recherche, les favoris Chromium, les tâches, les reprises et les téléchargements existants. |
| `home_operations_panel` / `unified_operations_panel` | Réutilise les filtres, lignes, Inspecteur et actions d’artefacts du Journal. |
| `HistoryFilterBar` / `JournalRow` / `RecordInspector` | Recherche, filtres Source/Statut, sélection et détails restent dans les composants existants du Journal. |

Échelle de départ à confirmer en points egui : titre de page 24, titre de zone 18, corps 13–14, aide 11–12; pas d’espacement de 4 avec groupes à 8/12/16; marges de panneau 12; boutons de 34–38 de haut. Garder les textes français sur une police déjà chargée par Desktop. La maquette ne mesure pas les contrastes ni la taille réelle des zones interactives.

## Adaptation aux fenêtres

Règles appliquées dans le code et contrôlées dans les captures post-build. Les seuils portent sur la largeur disponible dans la zone de contenu, après le rail et le panneau de navigation :

- **≥ 1500 points de contenu :** trois zones sur une rangée, environ 24/24/52.
- **820–1499 points :** Agents et Sites sont empilés dans une colonne de 42 %; Opérations prend 58 %. Les quatre indicateurs tiennent sur une rangée, et le titre partage sa ligne avec le bouton principal dès 820 points. Journal et Inspecteur sont côte à côte à partir de 620 points disponibles.
- **< 820 points :** empiler Agents, Sites et Opérations; les métriques s’affichent sur une rangée à partir de 820 points, en deux colonnes entre 520 et 819, puis en une colonne sous 520. Les filtres s’enroulent; listes et page défilent sans changer les données sélectionnées.

Il s’agit d’adaptation d’une fenêtre Desktop, pas d’une prise en charge mobile. Le focus se déplace vers le Journal depuis les raccourcis d’exécution et de reprise; les interactions navigateur et média demandent une revue native bout en bout.

## Implémentation et parcours de revue

La composition unique est implémentée dans `app/home_dashboard_ui.rs`; elle réutilise les présentateurs et actions de `sites.rs` / `sites/favorites_panel.rs` et `app/history_screen_ui.rs` sans recopier leurs requêtes ni leur persistance. Les mises à jour de l’accueil, du navigateur média et du journal restent séparées, avec le même contexte `projectId` actif. Le stockage Chromium des favoris et le périmètre canonique des opérations sont conservés.

Les messages d’erreur longs restent lisibles dans la file de reprises et dans les résultats/Inspecteur; leur état n’est pas indiqué uniquement par une couleur.

Parcours à couvrir en revue interactive : création de plan; détail d’exécution; erreur puis ouverture du résultat; ajout et gestion d’URL; tâche média échouée et tâche terminée avec téléchargement; filtres Journal puis sélection et inspection; reflow large/compact sans perdre la sélection.

## Résultat de la comparaison visuelle

Les deux maquettes et l’écran compilé conservent les actions visibles des trois captures, le contexte projet, les quatre métriques, les listes, les deux jeux de filtres, les résultats médias téléchargeables et l’Inspecteur. Le routeur n’a plus d’écrans Sites/Opérations; leurs panneaux pleine page et entrées de navigation ont été retirés, et leurs accès sont intégrés à Accueil agents. Les IDs des lignes sont tronqués pour la densité et restent consultables dans les détails.

**Limites :** les maquettes ImageGen restent des propositions statiques; les captures post-build servent à comparer le rendu du binaire, sans valider les contrôles cliquables. Les parcours médias et Navigateur nécessitent encore une revue interactive native. Les erreurs de compilation du harnais de tests sont consignées avec les vérifications de cette fiche. Les écarts de compteur média entre les captures utilisateur et l’état live sont documentés ci-dessus; les nombres restent des données dynamiques.

## Vérification post-build

`cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe. La cible `gui-diagnostics` compile également; le binaire secondaire `track-content-desktop-agent-update.exe` a servi aux captures pour laisser intact l’exécutable Desktop déjà ouvert. Les deux manifestes attestent une fixture synthétique, une révision inchangée et aucun plan créé.

| Fenêtre | Capture compilée | Vérification visuelle |
|---|---|---|
| **1280 × 820** | [home.png](implementation-captures-post-build/1280x820/home.png) — SHA-256 `78073EB9B8EE4CCF564E8940F929B4083ADD8602AE9CED75D0D9497DDA2D5C7E`; [manifeste](implementation-captures-post-build/1280x820/snapshots.json) | Quatre indicateurs sur une rangée; Agents et Sites empilés à gauche, Opérations à droite. La colonne gauche et le journal continuent sous la ligne de flottaison et se parcourent par défilement. |
| **1920 × 1028** | [home.png](implementation-captures-post-build/1920x1028/home.png) — SHA-256 `A37D0473572754368384034B0296390042F60D5F12D0D2C6BFA9D4BCCAF22F85`; [manifeste](implementation-captures-post-build/1920x1028/snapshots.json) | Agents, Sites et Opérations sont visibles côte à côte; Journal et Inspecteur restent côte à côte. |

La fixture diagnostique est synthétique et sans projet utilisateur réel; l’écran montre l’état sans projet importé. Les captures utilisent le thème Desktop de cette fixture et n’attestent pas de compteurs réels. `rustfmt --check`, `git diff --check` et la recherche des anciennes routes/panneaux passent; aucune référence à `Screen::Sites`, `Screen::History`, `LayoutSurface::Sites` ni à l’ancien panneau plein écran n’est restée dans le code natif.

La compilation du harnais `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` reste bloquée avant exécution par huit erreurs déjà présentes dans les tests : `storage.rs` lit `NativeProjectSummary.source`, champ absent, et plusieurs tests de `work_panel.rs` appellent `Workspace::open_tabs()`, méthode absente. Le test de navigation ajouté pendant cette tâche a été corrigé; ces huit erreurs ne proviennent pas de l’écran unifié. Les manifestes indiquent `actionParityTested: false` et `releasePackageTested: false`; la capture vérifie la disposition, pas les clics ni le paquet de distribution.

## Prompt ImageGen

Mode utilisé : outil ImageGen intégré, sans CLI/API. La maquette finale vient d’une génération initiale suivie d’une correction ciblée sur la coque Desktop, la largeur des zones et les tâches média live.

**Prompt de génération :**

> Créer une maquette d’interface native Desktop Track Content, thème clair, en un seul écran 16:9. Les trois images fournies sont des références fonctionnelles : image 1 pour Sites et médias, image 2 pour le tableau de bord des agents, image 3 pour le journal et l’Inspecteur. Ne pas faire de collage ou de trois vues séparées. Garder un rail compact, un contexte de projet actif, le bouton Créer un plan agent et quatre indicateurs (Plans récents 0, Exécutions 67, Actives 0, À reprendre 5). Placer dessous trois zones dans la même vue : Agents avec Plan et tâches, Exécutions récentes, Échecs et validations à reprendre; Sites et médias avec Fournisseur d’agent Meta AI, note du Navigateur, Sites favoris avec Ajouter une URL et Gérer les favoris, et Tâches avec des lignes Télécharger l’original; Opérations et résultats avec Actualiser, Portée des données, recherche, filtres Source/Statut, Journal à 196 entrées et Inspecteur vide Choisis un enregistrement. Style clair, bordures fines, accent turquoise sobre, contrôles natifs réalistes, texte français net; ne pas inventer de fonctions ni de compteurs.

**Prompt de correction appliqué :**

> Modifier uniquement la maquette générée pour restaurer la coque Desktop observée en live : barre de fenêtre, menus Fichier/Modifier/Affichage/Aide, sélecteur du projet actif, onglet Accueil agents sélectionné et rail Accueil/Projets/Nouvelle production/Paramètres. Retirer les entrées du rail Sites et Opérations. Ne pas montrer d’onglet séparé Sites et médias ou Opérations et résultats. Répartir les zones en environ 24 % Agents, 24 % Sites et médias, 52 % Opérations et résultats. Dans Tâches, montrer les données live : recherche photo échouée pixabay-photo-autumn-20261112, recherche photo terminée pixabay-photo-20261112 avec 8 résultat(s), recherche vidéo terminée pixabay-video-20261112 avec 8 résultat(s); conserver Télécharger l’original pour chaque ligne visible. Garder le reste, les métriques et les contrôles existants identiques, sans ajout de fonction ni de texte inventé.

**Prompt de finition appliqué :**

> Ajouter uniquement au panneau Sites et médias le titre exact « Recherche de médias » et la description exacte « Trouve des vidéos ou des images avec le fournisseur sélectionné. » au-dessus de « Fournisseur d’agent ». Préserver la coque, les libellés, les valeurs live, les trois zones et les autres contrôles sans aucun autre changement.
