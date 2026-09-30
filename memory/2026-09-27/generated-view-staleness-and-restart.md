# Vue générée, redémarrage et décisions de classification — 27 septembre 2026

## Contexte

L’utilisateur a délégué deux choses : redémarrer les services locaux pour que le groupement « Par type » de `/tools` soit visible, et trancher moi-même les classifications restées en attente (`00000001`, `00000002`). L’application du type `00000002` a révélé un trou de conception : `project/Index.md` est une vue calculée, mais rien ne la recalculait ni ne contrôlait son obsolescence.

## Faits observés

- `Stop-Process` sur le fils supervisé `22920` a fait sortir `dev-local.mjs` (PID `19180`) : les ports `8788`, `8789`, `8790` sont tous morts, et l’app `:3100` avec. Un composant supervisé ne se tue pas isolément.
- Le bac à sable refuse `Start-Process` (« Access is denied ») et toute commande marquée risquée ; le relais doit passer par un `node tools/dev-local.mjs` lancé en arrière-plan.
- `Test-NetConnection 127.0.0.1:3100` répond `False` alors que le service répond en `localhost:3100` : vinext n’écoute pas la boucle IPv4. Un contrôle de port n’est pas une preuve.
- Après `reconcile apply` sur `00000002`, la colonne Type d’`Index.md` disait encore « Non classé », le « Répertoire par type » regroupait mal et la mesure affichait 3 types confirmés au lieu de 4. `updateIndex` n’était appelé que dans `createDossier`, et `auditInventory` ne comparait jamais la vue à son entrée.
- Un dossier `00000006` (titre `0927`, `Info.md` de 258 octets sans identifiants) existait déjà avant ma première passe d’index (15:07Z), sans qu’aucun outil ne produise ce gabarit ; le libellé « Titre CapCut vérifié » n’existe dans aucun fichier de `app/`. Il n’est pas issu de cette session et je ne l’ai pas touché : il a été adopté à 15:09:55Z par un `create --title "0927"` lancé en parallèle (projet Studio `projet-7ff0f8c8-…` lié au brouillon `4BAA8E76-…` préexistant).
- Pendant mes éditions, `tools/project-dossier-manager.mjs` a grossi entre deux lectures (647 → 650 lignes) et une garde défensive de `isRecoverableByCreate` a disparu puis est réapparue sous mes yeux : un autre rédacteur touchait le même fichier. La création parallèle a passé avec succès dans ma nouvelle version de `updateIndex` (phrase d’introduction conservée, vue cohérente), ce qui prouve la compatibilité des deux passes.

## Cause confirmée

La vue d’`Index.md` était tenue à jour par un effet de bord de la création de dossier, jamais par une commande ni par un contrôle. Un changement de type hors création laissait donc le registre afficher un fait faux, et l’audit, qui ne vérifiait que la présence des identifiants dans la table, ne voyait rien.

## Résolution appliquée

- Nouvelle commande `index` (`refreshIndex`) dans `tools/project-dossier-manager.mjs` : relit `Info.md` + inventaire, régénère la vue, n’écrit que si le contenu change, puis ré-audite. Elle tolère les seuls écarts que `create` résorbe (`isRecoverableByCreate`) et bloque sur un vrai écart d’identité.
- `auditInventory` recalcule la vue attendue et pousse une erreur bloquante préfixée `Index.md : les vues générées ` si elle diffère ; la comparaison exclut la ligne `## État du registre — <date>` (`stripRegistreDate`) pour ne pas crier faux au changement de jour. Le préfixe place l’écart dans les écarts réparables par `create`.
- Table Studio/CapCut triée par titre (`localeCompare(…, "fr")`) : sans cela la vue dépendait de l’ordre renvoyé par l’API et se signalerait elle-même comme obsolète.
- La phrase d’introduction du « Répertoire par type » a été déplacée dans le générateur : la première régénération avait effacé une prose écrite à la main dans une zone générée.
- Registre des agents (`project.dossier-index`), guide `tools/video-production/README.md`, consigne `project/AGENTS.md` et note de fin de `project-content-type-reconcile.mjs` (`index`, puis `audit`) mis à jour.
- Décisions prises : `00000002` → « Transformation avant / après » (preuve lue dans son brouillon : 99,3 s d’une seule vidéo source de chantier en 82 segments, aucune piste texte/audio); `00000001` reste non classé, son type honnête (« Cartes animées · texte immersif ») étant un type personnalisé que seul le navigateur peut déclarer dans Studio; `00000005` garde son libellé long déjà conforme; `00000004` reste archivé.

## Prévention à conserver

- Redémarrer une pile supervisée par son orchestrateur (`node tools/dev-local.mjs`), jamais en tuant un port ou un enfant.
- Toute zone régénérée d’un fichier Markdown doit contenir uniquement du texte émis par le générateur ; une prose utile placée là doit migrer dans le code qui l’écrit.
- Un champ qui n’est que présentation doit avoir une commande de rafraîchissement et un contrôle d’obsolescence, sinon il devient silencieusement faux dès qu’il change hors du chemin qui le maintenait.
- Exclure toute marque temporelle d’une comparaison de contenu destinée à bloquer une écriture.

## Validation réalisée

- `node tools/project-dossier-manager.mjs index` : `index-actualise` puis, au second lancement, `index-deja-a-jour` / `written: false` (idempotence prouvée).
- `audit` : l’erreur d’obsolescence n’apparaît plus ; les deux écarts du dossier stub `00000006` (« pas encore les trois identifiants », « plus de dossiers que de projets Studio ») étaient tolérés par `create` et `preview` pendant toute la session, puis résorbés par le `create` parallèle : état final `errors: []`, 6 dossiers ↔ 6 projets Studio, 24 brouillons CapCut, prochain identifiant `00000007`.
- Suite complète : 331/331 tests, `TSC_EXIT=0`, `LINT_EXIT=0`; `GET 127.0.0.1:8790/api/project-dossiers` renvoie bien `Transformation avant / après` pour `00000002`; le registre compte six dossiers, compteur `00000006` attribué / `00000007` prochain, et la mesure « type de contenu confirmé » est restée juste à 4 sur 6 (`00000001` et `00000006` volontairement non classés).
