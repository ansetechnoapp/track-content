# Navigateur intégré — proposition visuelle — 14 octobre 2026

**Statut : proposition graphique à valider.** Aucun code Rust ni comportement de l’application n’a été modifié.

> Cette première exploration a été jugée trop peu aboutie. Elle reste archivée pour garder l’historique; la proposition actuelle et ses deux directions sont dans [V2](../browser-panel-redesign-v2-2026-10-14/README.md).

## Visuel

![Proposition du dock Navigateur avec barre Chromium native conservée](browser-panel-concept-compact-1600x980.png)

[Voir le panneau à sa taille complète](browser-panel-concept-detail.png).

La direction **graphite et sauge** donne plus de contraste au dock, réduit les rangées d’actions à trois groupes lisibles et distingue clairement la sélection de page. Le contenu CEF conserve sa barre Chromium, ses favoris et sa page. Le visuel ne dessine donc pas une seconde adresse ni une fausse barre de favoris dans egui.

## Écran, code et preuves

- Écran ciblé : panneau partagé **Navigateur**, ancré à droite. L’accès passe par l’onglet **Navigateur** du panneau; le dock reste disponible depuis les destinations où il est autorisé.
- Propriétaires d’interface : `src/app/work_panel_ui.rs` pour le panneau partagé, `src/sites.rs::compact_browser_ui` pour les commandes compactes, `src/sites/flow_browser/ui.rs` pour la sélection/import Flow, et `src/sites/browser_tabs.rs` pour les pages.
- La capture de départ est [right-compact.png](../cef-native-bookmark-bar-2026-10-13/validation/right-compact.png). Elle montre les pixels GDI du vrai HWND CEF : barre Chromium, favoris et page locale « CEF dock resize regression ». Cette page et le profil sont des données de diagnostic synthétiques. Le dock partagé est affiché depuis Accueil agents; la proposition porte sur le dock commun, pas sur cette destination.
- Le binaire associé à cette revue a le SHA-256 `68918426e3d7c26df6efda3a269d0fd6c2ebdbd01da841b72e898579926d563a`. La fenêtre Desktop est actuellement fermée (`agent-control status` : `running:false`) et le binaire local actuel a le SHA-256 `72c741bba29c7cc1ae695ac8f05780360b2ee203f3f442e6eacf20d61372cebf`. Les deux builds ne sont pas identiques : cette proposition n’est donc pas une validation visuelle du code courant.
- La composition conserve les pixels CEF du screenshot et remplace seulement le rendu egui du panneau supérieur et du rail de pages. La comparaison avec les sources confirme les libellés et les contrôles présentés; la comparaison visuelle avec le build courant reste à refaire lorsque son écran sera disponible.

## Spécification de la proposition

| Zone | Présentation proposée | Action et état à préserver |
|---|---|---|
| Onglets du panneau | Fond clair du shell, onglet **Navigateur** actif avec soulignement sauge; **Accueil**, `+`, agrandir et fermer restent visibles | Sélectionner/ajouter une vue du panneau, agrandir ou masquer le dock |
| En-tête | **Navigateur intégré** en blanc sur fond graphite | Titre de l’interface existante |
| Raccourcis | **Favoris** et **Ouvrir** sur une première rangée, boutons secondaires | **Favoris** ouvre le gestionnaire CEF; **Ouvrir** garde sa commande actuelle |
| Actions Flow | **Sélectionner les médias** puis **Importer (N)**, en état désactivé tant que le projet requis n’est pas choisi | Sélection, pause, import, vérification, reprise et erreurs restent ceux du contrôleur existant |
| Projet cible | **Choisir un projet** devient l’action visuellement prioritaire en état projectless | Une fois un projet sélectionné, conserver **Projet cible : …** et **Médias du projet** |
| Pages | Rail sombre compact, `+`, index actif sauge, fermeture visible | Créer, sélectionner et fermer des pages; garder le seuil responsive actuel pour passer à la liste titrée |
| Vue Web | Fenêtre CEF conservée comme surface native, sans bord arrondi appliqué sur son HWND | Barre d’adresse, précédent/suivant, étoile, favoris et menus restent gérés par Chromium |
| États d’information | Petites lignes avec couleurs de succès, avertissement et erreur distinctes | Garder **Réessayer**, retours de synchronisation, statut Flow, erreurs et reçus d’import lorsqu’ils sont présents |

### Gabarit montré

La capture montre le dock compact à 330 px : rangée de raccourcis, actions Flow, sélection de projet, puis rail compact. Les actions de média sont désactivées parce qu’aucun projet n’est sélectionné. La page locale visible dans la capture de base est une fixture synthétique; elle ne représente pas une page ou des favoris réels de l’utilisateur.

### Mouvement

Aucune animation décorative n’est proposée. Les états sélectionné, désactivé, attente et erreur restent immédiatement visibles. Aucun réglage de mouvement réduit n’est supposé.

## Limite avant implémentation

La demande porte ici sur le visuel à valider. L’image donne une direction concrète, mais elle ne certifie pas les pixels du build courant : une nouvelle capture native de la fenêtre correspondante sera nécessaire avant tout handoff d’implémentation.

Le rendu est reproductible avec `python render_mockups.py`.
