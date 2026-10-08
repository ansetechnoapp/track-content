# v5.19 — Registre des projets et import natif

Cette reprise audite les destinations natives **Projets** et **Importer**. Les écrans métier React de `/tools` restent hors périmètre. Le shell natif Outils web, sa WebView2 et ses docks restent dans la refonte globale.

La capture courante et les imports de cette tranche utilisent une racine `project/` de diagnostic synthétique isolée sous `%TEMP%`. Aucun registre de production n’a été lu. Aucun projet n’a été créé, activé, importé ou synchronisé manuellement.

## Comparaison des interfaces

| Surface | Interface actuelle vérifiée | Écart avec la galerie v5 | Proposition v5.19 |
|---|---|---|---|
| Registre | `projects_screen` mêle synchronisation, compteurs, cartes, identifiants et actions. Il affiche le chemin absolu de la racine canonique et conserve `Activer` sur le projet déjà actif. | L’ancienne page « Projets et import » regroupe plusieurs intentions dans une page unique, sans inspecteur d’identité ni distinction nette entre sélectionner, créer et importer. | [Registre et inspecteur](native/projects-registry-inspector.png) séparent liste filtrable et fiche, affichent le contexte actif une fois et retirent l’action redondante sur le projet déjà actif. Le chemin local devient un détail copiable plutôt qu’un texte permanent. |
| Création | Le titre est prévisualisé puis doit rester identique à celui vérifié avant confirmation. | Une carte générique ne montre pas le lien de garde entre titre, dossier cible, précontrôle et confirmation. | [Création avant aperçu](native/projects-create-before-preview.png) met les trois étapes et la confirmation liée au titre au premier plan; confirmer reste indisponible tant qu’un aperçu valide du même titre n’existe pas. |
| Choix d’import | La page empile l’import de base D1 SQLite et celui d’un export navigateur localStorage/IndexedDB. | L’ancienne proposition confond sélection de source, aperçu et confirmation dans une page empilée. | [Sélecteur de source](native/projects-import-source-picker.png) présente deux parcours distincts, chacun avec sa propre séquence source → aperçu → confirmation. |
| Import D1 | Le lecteur récapitule projets, révisions, checkpoints, conflits et liaisons, puis relit l’empreinte avant copie. | L’aperçu générique ne rend pas les décisions par projet assez visibles. | [Revue D1 illustrative](native/projects-import-d1-review-synthetic.png) montre les décisions et l’état de liaison par ligne; les valeurs sont fictives et aucune base n’a été ouverte. |
| Export navigateur | Le JSON est borné à 512 Mio; le parcours résume les magasins, entrées, conflits, liaisons et reçu. | Une liste de compteurs ne sépare pas l’intégrité de la source des décisions d’import. | [Revue navigateur illustrative](native/projects-import-browser-review-synthetic.png) met l’empreinte, l’intégrité conservée et l’idempotence à côté de l’inventaire; le fichier et les nombres sont fictifs. |

## Maquettes

- [Contact sheet v5.19](native/projects-v519-contact-sheet.png)
- [Notes de correspondance code–capture–maquette](implementation-notes.md)
- [Manifeste des captures et empreintes](../observations/build-current/projects-current-v519-manifest.json)

Les scènes de revue d’import sont des propositions d’interface statiques. Elles ne signalent pas qu’une opération a été lancée ou qu’un reçu existe. Les états de source invalide, empreinte changée, import en cours, reprise, rejet d’un conflit et reçu déjà appliqué restent à maquetter avant tout développement.
