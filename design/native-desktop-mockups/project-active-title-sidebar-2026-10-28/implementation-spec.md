# Spécification — titre actif dans le panneau Projets

## Tâche et friction observée

Depuis **Studio de montage**, identifier le projet actif immédiatement, avant de parcourir la liste. Dans la capture jointe, son nom apparaît dans la rangée commune; le projet sélectionné apparaît aussi plus bas dans la liste. La pointe de la flèche cible l’espace entre le champ de recherche et la première ligne du panneau Projets. Le nom rejoint cet espace et quitte la rangée commune.

## Présentation proposée

- Garder la ligne **PROJETS** et son compteur.
- Garder le champ existant **Rechercher par numéro ou titre…** à sa place; le champ reste interactif et conserve son filtrage.
- Entre la recherche et la liste, afficher **PROJET ACTIF** puis le titre actif exact. Le nom long peut revenir à la ligne; le texte intégral reste consultable au survol.
- Décaler verticalement la liste, sans changer son ordre ni ses lignes. Le projet actif garde son état de sélection dans la liste.
- Retirer le titre actif de la rangée commune Windows. Ne changer ni les onglets, ni les sélecteurs de surface, ni le bouton de panneau.

## Correspondance avec le code

| Élément | Source/comportement conservé |
|---|---|
| Titre affiché | `self.shell.project_title`, déjà utilisé comme nom du projet actif |
| Emplacement | `project_selector_ui::active_project_sidebar` |
| Recherche et liste | Même `search_query`, filtre, ordre du registre et cartes |
| Activation d’une ligne | Même appel à `try_activate_project_identity` |
| Titre global retiré | Les appels Windows à `active_project_title_label` dans `shell_ui.rs` |

Ce changement n’ajoute aucune action ou mutation du registre. Le nom reste une information; il ne devient pas un bouton. Les autres plateformes gardent leur sélecteur existant.

## Capture et maquette

- La capture baseline fournie par l’utilisateur fait **1919 × 1031** pixels. Elle montre Studio de montage, le panneau Projets ouvert, le projet actif **Expérience avec une bouteille Mirinda**, sa ligne sélectionnée et le dock Outils web. SHA-256 : `C371DCE7FA04FE96140DBF0A535D6CE16B31F7B63364D1C78A6746D64CDD1500`.
- L’identifiant de build de cette capture n’est pas disponible. `agent-control status` a retourné `running: false` et aucune session, donc aucune capture live supplémentaire du build utilisateur n’a été possible.
- Comparaison code/capture pré-code : le build diagnostique `9f2c21adec2c66c2791eb32b4e36c5a5d54c5e4aaf0d738788c1a7e6a97b9423` (exécutable SHA-256 `a5b23ffd17e67eac3aa22b46b0712efaf874d8a6de18623c119a25dcf2f08c53`) affichait encore le titre de sa fixture dans l’en-tête local du Studio. La capture correspondante est `source-current-build-text-audio-9f2c21ad-1919x1031.png`, 1919 × 1031, SHA-256 `e701f3d6168c62802fec548b8e20540e4ecfd5d3826dd92eecaa9c0a89ad90a1`. La fixture est synthétique; il s’agit du code avant la correction décrite ici et la capture utilisateur provient d’un build inconnu.
- `proposal.png` est composée de façon déterministe à partir de cette capture. Les libellés et le contenu hors zone modifiée restent les pixels d’origine. La maquette retire les annotations jaunes, garde la recherche à sa place, place le titre entre la recherche et la liste et décale les lignes; elle n’est pas une capture de l’application.

## Revue

La capture native post-build confirme que le nom long de la fixture tient sur une ligne entre la recherche et la liste. Le champ de recherche reste visible, le projet garde son cadre de sélection, et le Studio conserve son titre et son sous-titre. La capture diagnostique utilise une fixture synthétique et un thème sombre; elle ne qualifie ni le registre utilisateur de 12 projets, ni les interactions de recherche/sélection, ni le panneau fermé. Le dock CEF n’apparaît pas dans cette surface. Aucun test automatisé n’a été lancé et aucun mouvement n’est proposé.

Le premier contrôle de packaging a refusé le runtime de développement local (manifeste schema 1, sans protocole CEF 7). Le runtime source a ensuite été recompilé avec `browser-runtime/build.mjs --incremental` en 1 min 30; son manifeste schema 2 / protocole 7 et ses codecs sont confirmés. Le premier build Desktop a relevé deux appels CEF locaux qui n’avaient pas passé les nouveaux paramètres d’occlusion, ainsi qu’un emprunt de piste conservé pendant l’insertion d’un clip. Les vues CEF locales transmettent désormais des paramètres vides, et le code du clip conserve son identifiant avant l’insertion. Le build diagnostique final `97d71c1c0753fd976042afb1ac3979c13eaefbcbdb91973b4e7bf3844112368f` compile avec le protocole CEF 7; l’exécutable est SHA-256 `1a1e276014465df2fd1b5f8065a8da163fd1584f9f268b1deb4328cddd13e976` (80 199 680 octets). Le manifeste runtime est SHA-256 `ec6de0c624c4a740780546d22e2de92bd471e233756e9721da0eeef7ec93c03b`.

La capture [post-build 1919 × 1031](postbuild-diagnostic-97d71c1c-1919x1031.png) fait 194 194 octets, SHA-256 `0f44aa4ce3e209983ce2e53bdf577dad28e1a81761945aefe713b2f3152dfdfc`. Elle provient du framebuffer egui, pas d’une fenêtre CEF enfant. Le profil Desktop et `LOCALAPPDATA` sont tous deux isolés sous `%TEMP%`.
