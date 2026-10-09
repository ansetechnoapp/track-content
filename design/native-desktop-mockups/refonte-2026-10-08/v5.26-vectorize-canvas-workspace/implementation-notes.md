# Vectorize — spécification v5.26

## Sources observées

- Propriétaire actuel : [`vectorize_ui.rs`](../../../../native/track-content-desktop/src/app/vectorize_ui.rs), méthode `vectorize_module_screen`; le formulaire des commandes enregistrées appartient à `script_ui.rs`.
- Build de base : exécutable `gui-diagnostics`, SHA-256 `ed0527ee6a19dc1c9edb9594372adc3cac8693b29f735d314bfdd37b5e8f6799`, viewport 1600 × 1000.
- Captures fraîches : [liaison active, sans lecture](../observations/build-current/module-vectorize-current-v526-linked-empty.png), SHA-256 `27e7baf64f5733ebb11fda227cc00fd2d154284d559a020ef4f37c749a744f08`; [sans projet](../observations/build-current/module-vectorize-current-v526-projectless.png), SHA-256 `eca5376579cec6ac97b6071702670ca4f8d6aed9ee4212c0d0004fe0f3a6a012`.
- Fixture active : `projectId=gui-fixture`, `draftId=GUI-FIXTURE-DRAFT`, titres Studio et CapCut identiques, révision synthétique, aucun média. Le thème `Auto` rendu sur le poste de diagnostic est clair. Aucune action n’a été activée; `actionParityTested=false`.

## Code comparé aux captures

Les deux captures correspondent à `vectorize_module_screen` et au shell natif. Le corps actuel affiche un contexte projet, le bouton de lecture CapCut, le formulaire Profil/Prompt, l’avertissement de sélection et les trois sélecteurs d’actions natifs. Sur la fixture liée, `Actualiser les images CapCut` est actif; sans projet, il est désactivé et le texte de garde exact apparaît. Les trois sélecteurs restent actifs dans les deux états et ouvrent un formulaire; ils ne lancent aucun traitement. Les commandes réelles dans ces formulaires sont soumises aux gardes et restent bloquées tant que source, précontrôle, résultat ou confirmation requis manquent. Le profil est `Illustration couleur`; le prompt est vide, le compteur vaut `0 / 600 unités` et `Copier le prompt` est visible.

Le rapport `sources_report` est absent : la liste filtrée sur `kind=photo`, la sélection, le visionneur de source et les dimensions ne sont donc pas visibles. Aucun précontrôle, progression, résultat, artefact ou aperçu SVG n’est affiché. Ces états sont conditionnels dans le code et restent à capturer. Le registre de commandes se charge à la première ouverture de la section des raccourcis; son formulaire dépend de l’action choisie.

## Composition proposée

À largeur 1600, le corps conserve le contexte projet dans un ruban compact, puis utilise trois zones distinctes :

1. **Ressources** : titre `Images du brouillon`, action `Actualiser les images CapCut`, état vide avant lecture. Après réponse, afficher les seules photos du rapport et leurs noms, dimensions, disponibilité, commandes `Copier le nom` et `Copier l’identifiant`; la sélection existante reste la seule source de l’aperçu.
2. **Aperçu** : grande scène sombre vide au départ; lorsqu’une photo est sélectionnée, afficher l’aperçu local existant et ses dimensions. Garder le rappel que l’inspection ne modifie pas le brouillon. Une source absente ou un échec d’aperçu conserve son message d’erreur réel.
3. **Inspecteur** : garder le sélecteur `Profil` et ses quatre valeurs, le `Prompt associé (facultatif)`, sa limite de 600 unités UTF-16 et `Copier le prompt`. Le panneau des raccourcis enregistrés reste celui du registre natif : `Précontrôler Vectorize`, `Vectoriser et animer l’illustration`, `Ajouter le rendu dans une nouvelle piste CapCut`. Ces boutons choisissent une action et ouvrent son formulaire; seul le contrôle d’exécution du formulaire démarre un précontrôle, un rendu ou une écriture. Les noms et gardes viennent du catalogue, jamais de libellés codés comme nouvelles commandes.

La maquette active garde les mêmes valeurs et boutons que le code. Elle n’ajoute aucun exemple de photo, aucune miniature, donnée, métrique, opération ou sortie fictive. La variante sans projet affiche `projectId : aucun · draftId : aucune liaison`, le garde de liaison, un bouton de lecture désactivé et les mêmes trois sélecteurs actifs; les commandes de lancement restent régies par leurs formulaires et leurs gardes.

## Contrats à préserver

- Lire le brouillon seulement quand `vectorize_link_ready()` confirme la liaison exacte et que la requête n’est pas déjà chargée.
- Invalider la précontrôle si la photo, le profil ou le prompt change; ne l’accepter que pour le même projet, brouillon, révision, source, profil et empreinte du prompt.
- Garder le lancement dans les formulaires de scripts et dans le flux d’approbation Desktop. La sélection d’un raccourci ne lance rien.
- Afficher progression, reçu, artefacts, actions d’ouverture/copie, aperçu SVG et lecteur vidéo depuis leurs états natifs existants. Les mutations CapCut restent append-only et exigent la confirmation requise.
- Sur largeur réduite, empiler dans l’ordre Ressources → Aperçu → Inspecteur; conserver chaque commande et le défilement. Seuils et clavier restent à confirmer avec une capture étroite.

## Mouvement et limites de preuve

Aucune animation décorative. Le changement de sélection reste immédiat; une progression visible ne change qu’à la réception des états du moteur natif. Les deux maquettes sont des images déterministes 1600 × 1000, pas des captures d’application. Elles sont comparées aux captures actives et projectless ci-dessus. Les états avec rapport, résultats et la fenêtre native à d’autres tailles ne sont pas encore prouvés.

## Après implémentation — état initial, 9 octobre 2026

`vectorize_ui.rs` réorganise maintenant l’écran en trois colonnes `Ressources → Aperçu → Inspecteur` à partir de 1060 points, puis en deux colonnes et en pile sur les vues plus étroites. Le panneau Inspecteur contient le profil, le prompt, l’avertissement et les sélecteurs du registre natif. L’état vide du plateau central est centré verticalement. Le cadre suit les couleurs du thème courant; aucune palette n’est forcée.

Les captures fraîches [avec fixture active et liaison synthétique](../observations/build-current/module-vectorize-current-v526-linked-final.png) et [sans projet](../observations/build-current/module-vectorize-current-v526-projectless-final.png) viennent du build `gui-diagnostics`, SHA-256 `c54f58fd560cd898a4b5e5efa4bd84dac05d5b4706732ad6b3d8b296d29e916b`, à 1600 × 1000. Les deux profils et racines de projet sont isolés sous `%TEMP%`; `gui-fixture` / `GUI-FIXTURE-DRAFT` est synthétique et ne contient aucun média. La première capture garde l’actualisation disponible; dans la seconde, cette commande est désactivée et la garde de liaison est visible.

Inspection visuelle confirmée : les trois boutons du registre restent actifs et visibles dans les deux états; ils sélectionnent une action et ouvrent son formulaire, sans lancer de précontrôle, rendu ni écriture. Aucun formulaire n’a été ouvert. Révision de fixture inchangée, aucun plan, décision, run ou tâche. `actionParityTested=false`; les vues étroites, source sélectionnée, résultat et étapes d’exécution restent à vérifier. Voir le [manifeste avec empreintes](../observations/build-current/module-vectorize-current-v526-manifest.json).
