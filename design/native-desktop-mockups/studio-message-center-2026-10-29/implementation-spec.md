# Messages du Studio sous Contexte actif

État : maquette revue et implémentation source appliquée. La capture utilisateur ne montre pas l’identifiant du build; l’agent-control confirme le même écran Studio, le même projet et une fenêtre de 1920 × 1032 points. Le snapshot live a expiré, donc aucune nouvelle capture native du build modifié n’a été obtenue.

## Parcours visé

Dans **Studio de montage → Montage vidéo**, l’utilisateur constate qu’un rendu a échoué, puis ouvre l’icône **Contexte actif** indiquée par la flèche rouge. Le détail de l’échec est visible dans la section **MESSAGES DU STUDIO**, sans occuper l’espace au-dessus de « Montage enregistré ».

## Décision de présentation

- Garder le bouton existant **Contexte actif** et son comportement d’ouverture au survol/clic. Ajouter les messages du rendu dans le popover existant, sous le titre d’écran et avant la fiche **Projet actif**.
- Déplacer tout l’état `CompositionRenderStatus` : progression, message de résultat, version terminée et détail d’échec. Retirer aussi la copie de progression dans l’atelier **Texte & audio** pour éviter un doublon.
- Associer l’état au projet qui a lancé le rendu; ne pas afficher son badge ou son message après un changement vers un autre projet.
- Si un rendu de l’ancien projet termine encore en arrière-plan, l’indiquer comme état transversal sans montrer son erreur sous le nouveau projet.
- Une tentative de démarrage rejetée pendant qu’un rendu est actif ne doit pas remplacer son statut ni faire croire que le moteur est arrêté.
- Afficher une pastille sur l’icône tant qu’un état de rendu existe. Pour une erreur, afficher `!` sur fond rouge et une infobulle qui dirige vers **Messages du Studio**. Les autres états utilisent le point d’accent.
- Conserver la fiche de contexte, le projet actif et son association CapCut après la section de messages. Utiliser la largeur existante de 378 points et son défilement vertical.
- Si aucun statut de rendu n’existe, afficher **Aucun message récent.** Aucun historique durable, commande de fermeture ou action de reprise n’est ajouté; le statut garde le cycle de vie existant du rendu.

## Contenu exact et états

| État de `CompositionRenderStatus` | Présentation dans Messages |
|---|---|
| `error.is_some()` | `ÉCHEC DU RENDU`, `message`, puis `error` en couleur d’erreur |
| `running == true` | `RENDU EN COURS`, `message` et la barre de progression existante |
| Rendu terminé | `RENDU TERMINÉ`, `message`, numéro de version et destination existante de la vidéo |
| Aperçu vérifié ou rendu annulé sans erreur | `APERÇU PRÊT` ou `RENDU ANNULÉ` avec le `message` |
| Rendu actif d’un autre projet | `RENDU D’UN AUTRE PROJET` avec une consigne d’attente neutre, sans détail de l’ancien projet |
| `None` | `Aucun message récent.` |

Dans la capture fournie, les deux textes restent exactement **« Le rendu a échoué. »** et **« La page de rendu du logiciel a été fermée. »** Le titre du projet **Expérience avec une bouteille Mirinda** et l’état **Un projet CapCut est associé.** viennent du contexte réel visible et confirmé par `desktop status`, pas d’une fixture synthétique.

Les erreurs de chargement/sauvegarde de composition gardent leurs commandes **Réessayer** actuelles dans le panneau de montage; cette demande vise le statut du rendu montré dans le cadre rouge.

## Mapping code–capture

- Le cadre rouge vise la carte issue de `composition_editor_ui` qui rend `workspace.composition_render.status` (`src/app/editing_studio_composition_ui.rs`). Les deux lignes correspondent à `CompositionRenderStatus.message` et `.error` (`src/editing_studio/workspace/composition_render.rs`).
- La pointe de la flèche vise `Icon::Context`, dans le groupe **Navigateur / Contexte actif / + / À droite / En bas** de `native_titlebar::workspace_action_buttons_ui`. `Icon::RightPanel` est plus à droite et garde son action de dock.
- La fiche ouverte et son ancre sont déjà implémentées dans `shell_ui.rs::render_active_context_access` / `render_context_panel`; la source calcule une largeur de 378 points et conserve le panneau verticalement scrollable.
- L’état live au moment de l’audit confirme `screen=editing-studio`, le titre du projet et le viewport 1920 × 1032. La capture jointe mesure 1919 × 1027 pixels; son build exact n’est pas inscrit dans l’image.

## Revue de la proposition et de l’implémentation source

- La hiérarchie suit l’erreur du rendu : le titre d’écran, puis **MESSAGES DU STUDIO**, l’échec et son détail; le projet actif reste visible en dessous.
- L’erreur n’apparaît plus dans la carte inline; la pastille `!` indique où lire le message. Le code couleur est accompagné d’un libellé explicite.
- Le popover recouvre une partie de l’inspecteur pendant son ouverture, comme le fait déjà la fiche **Contexte actif**; l’ordre de fermeture et le routage restent ceux du contrôle existant.
- Les libellés d’erreur, le titre du projet, les actions de fenêtre et les contrôles de timeline sont conservés. La proposition ne crée pas d’action de fermeture, de réessai ou d’historique.
- Le code garde le popover et son interaction existants; il rend la section depuis `CompositionRenderStatus`, affiche une pastille sur **Contexte actif** et réserve `!` au statut d’erreur.
- La carte de statut du rendu et la progression répétée dans Texte & audio sont supprimées. Les messages séparés de sauvegarde/chargement de composition gardent leurs boutons **Réessayer**.

## Sources et limites

- `user-capture-error-state-1919x1027.png` : capture utilisateur sans flèche; le cadre rouge identifie le statut à déplacer.
- `user-capture-target-icon-1919x1027.png` : seconde capture utilisateur où la flèche identifie l’icône de contexte.
- `proposal-message-center.png` : composition déterministe de la proposition, rendue par `render-message-center.ps1`; ce n’est pas une capture du logiciel après modification.
- `agent-control snapshot` a échoué avec un délai d’enregistrement dépassé. Aucune interaction du popover dans la fenêtre live ni aucun rendu post-implémentation n’est déclaré comme vérifié. `rustfmt --edition 2024 --check` passe sur les fichiers Rust modifiés sauf `shell_ui.rs`, où il signale une ligne non formatée dans le changement préexistant du sélecteur de projet; cette ligne est conservée. `git diff --check` passe. Trois tests ciblés couvrent le lien au projet, l’activité d’un rendu précédent et la préservation d’un rendu actif face à un démarrage rejeté; ils n’ont pas encore été exécutés. Le `cargo check` ciblé a été annulé après avoir attendu le verrou partagé du dossier `target`, actuellement utilisé par d’autres commandes Cargo.
