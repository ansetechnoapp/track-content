# Accès complet des agents au logiciel

Tout ce que l’interface sait faire est appelable en ligne de commande. Commencer ici quand aucune commande dédiée ne convient. Les commandes `agent-control.mjs` ci-dessous se lancent avec `node native/track-content-desktop/agent-control.mjs`.

## Trouver et appeler une action

```powershell
track-content-desktop --compact desktop rpc list browser        # actions, paramètres, garde
track-content-desktop --compact desktop rpc browser.state       # appel sans paramètre
track-content-desktop --compact desktop rpc browser.session.select --params-file demande.json
```

- Sous PowerShell, écrire les paramètres dans un fichier : les guillemets de `--params` sont souvent perdus.
- `params` liste les noms relevés dans le code. Il ne dit pas lesquels sont obligatoires : un refus `invalid_params` le précise.
- Une commande `browser.*` rend `state: applied` une fois appliquée, ou échoue avec le motif réel. `pending` veut dire qu’elle n’a pas encore été traitée.
- `applied` signifie que le logiciel a accepté et lancé l’action. Pour une page qui charge ou un moteur qui redémarre, relire `browser.state`.

## Actions protégées

`gate` vaut `user_decision` (approuver, trancher) ou `irreversible` (supprimer, purger, déconnecter). Ces actions restent possibles, mais demandent les mots de l’utilisateur :

```powershell
track-content-desktop --compact desktop rpc artifacts.purge --params-file demande.json --user-authorization "vide les anciens rendus"
```

- Citer une phrase réellement écrite par l’utilisateur. Ne jamais l’inventer ni la déduire.
- Sans elle, rien n’est envoyé. Avec elle, la citation est ajoutée à `agent-authorizations.jsonl` dans le dossier de données.

## Extensions et sessions du navigateur

```powershell
track-content-desktop --compact browser extensions status       # marche aussi logiciel fermé
track-content-desktop --compact browser extensions update
track-content-desktop --compact browser session list
track-content-desktop --compact browser session select <id>     # redémarre le moteur s’il y a une extension à appliquer
```

- États par session : `shared` (copie partagée), `store` (installée ici seulement), `removed` (supprimée ici), `null` (absente).
- Une extension installée ou supprimée dans une session l’est dans toutes au prochain démarrage du moteur.
- Les mises à jour sont cherchées toutes les 24 h. Une version qui demande plus de droits apparaît dans `blocked_update` et attend `update <id> --accept-permissions`.
- Le mode `controlled` ne lance pas la synchronisation automatique : utiliser `browser extensions sync`.

## Boîtes de dialogue Windows

« Ajouter l’extension ? » ou un sélecteur de fichier échappent à CDP.

```powershell
node native/track-content-desktop/agent-control.mjs dialogs
node native/track-content-desktop/agent-control.mjs dialog-click <hwnd> "Cancel"
node native/track-content-desktop/agent-control.mjs dialog-click <hwnd> "Select Folder" --text "C:\dossier\extension"
```

Recopier le libellé rendu par `dialogs` : il suit la langue de Windows. Seules les fenêtres du logiciel sont visibles. Si une action accepte un chemin (`install_local`, par exemple), la préférer au sélecteur.

## Essayer sans risque

```powershell
node native/track-content-desktop/agent-control.mjs sandbox-start essai
node native/track-content-desktop/agent-control.mjs --sandbox essai cli browser extensions status
node native/track-content-desktop/agent-control.mjs sandbox-stop essai      # ferme et efface; --keep conserve
```

L’essai a ses propres données et médias. `sandbox-stop` ne ferme que le processus qu’il a lancé. `--sandbox` se place avant `cli`.

## Ajouter une action

1. L’écrire dans `src/ui_bridge/`, puis lancer `pnpm run desktop:rpc-catalog` : un test échoue si le catalogue est périmé.
2. Si elle vaut décision de l’utilisateur ou détruit des données, l’ajouter aux règles de `agent-control/rpc-catalog.mjs`.
