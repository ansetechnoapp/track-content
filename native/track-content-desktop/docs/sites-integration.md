# Sites et médias intégrés

## État de la fonctionnalité

**Navigation, CDP et gestionnaire intégrés dans les sources, fenêtre non encore qualifiée :** Sites et `/tools` partagent un seul propriétaire natif de WebView active et des profils persistants distincts. Les deux surfaces acceptent tout domaine HTTP/HTTPS et activent CDP en permanence; `browser cdp` donne le point actif et les agents peuvent piloter directement les pages, sans allowlist ni approbation CDP distincte. Les cinq favoris initiaux restent des raccourcis.

L’écran natif **Sites et médias** ouvre une seule vue WebView2 dans la fenêtre egui avec [Wry](https://github.com/tauri-apps/wry) 0.57.0. Il propose Meta AI, Google Flow, Google Vids, Pexels et Pixabay dans cet ordre. Le profil de connexion est propre à Track Content Desktop (`%USERPROFILE%\.track-content\TrackContent\Desktop\sites-profile`) : aucune session Chrome n’est copiée ou présumée.

| Fournisseur | Ouvrir et naviguer dans l’application | Commandes d’agent vérifiées |
|---|---|---|
| Meta AI | Oui, connexion manuelle dans la vue intégrée | Aucune. Génération et récupération désactivées jusqu’à vérification d’un parcours connecté. |
| Google Flow | Oui, connexion manuelle dans la vue intégrée | Aucune. Génération vidéo et export désactivés jusqu’à vérification du projet, du quota gratuit et du fichier exporté. |
| Google Vids | Oui, connexion manuelle dans la vue intégrée | Aucune. Préparation et export désactivés jusqu’à vérification avec un compte. |
| Pexels | Oui | Recherche et téléchargement par API officielle, avec une clé Pexels. |
| Pixabay | Oui | Recherche et téléchargement par API officielle, avec une clé Pixabay. |

L’état `available_with_api_key` indique seulement qu’un adaptateur API existe. Le précontrôle vérifie le projet, la destination et la présence de la clé; il ne garantit pas le quota courant ni l’acceptation d’une requête distante. Aucun parcours ne déclenche un achat ou une activation payante.

## Navigation intégrée

- Wry 0.57.0 héberge WebView2 dans la zone réservée par egui. La vue est construite et redimensionnée depuis le fil GUI; le profil, l’historique et les tâches sont conservés localement.
- CDP est toujours activé sur chaque WebView2. Les agents obtiennent le point local dynamique avec `browser cdp` puis peuvent utiliser le protocole complet pour naviguer, inspecter et exécuter des scripts dans la page.
- Les navigations manuelles acceptent tout domaine en HTTP ou HTTPS, y compris les redirections de connexion vers un autre domaine. Les autres schémas et les URL contenant des identifiants sont refusés. Les fenêtres séparées sont refusées et signalées; la WebView reste une vue unique. Toute navigation de page différente de la navigation demandée suspend les actions automatisées; une reprise future devra vérifier de nouveau son contexte.
- Le gestionnaire permet d’ouvrir, d’ajouter, de rechercher, de renommer, de réordonner et de supprimer des favoris. La liste initiale contient les cinq sites représentés sur la capture du navigateur; ces raccourcis ne limitent pas les adresses qu’on peut saisir.
- `sites runtime` vérifie `wry::webview_version()` sans ouvrir une page et indique la version ou le diagnostic. L’application fait ce contrôle avant de construire la vue. Le runtime Microsoft Edge WebView2 doit déjà être installé; l’application n’en télécharge pas un. Une absence ou une erreur donne un diagnostic et laisse la vue fermée.
- Un téléchargement manuel depuis la page est isolé dans `%USERPROFILE%\.track-content\TrackContent\Desktop\site-downloads`; les noms sont assainis et seuls les formats image/vidéo usuels sont acceptés. Ces téléchargements manuels ne sont pas des résultats d’agent ni des artefacts enregistrés au projet.

## Clés Pexels et Pixabay

L’utilisateur saisit la clé dans le panneau du fournisseur. Elle est enregistrée ou supprimée via le Gestionnaire d’informations d’identification Windows, jamais dans SQLite ou la demande JSON. Les clés ne doivent pas être copiées dans un journal, un argument de processus ou un fichier de projet. La clé Pixabay est transmise à l’API selon son format documenté; les messages d’erreur ne reproduisent pas l’URL de requête.

Références API : [Pexels](https://www.pexels.com/api/documentation/) · [Pixabay](https://pixabay.com/api/docs/).

## CLI JSON fermée

Les commandes publiques sont exposées par l’exécutable Desktop. Elles renvoient du JSON sur stdout et les erreurs de validation sont retournées comme erreurs de commande.

```text
TrackContentDesktop.exe sites catalog
TrackContentDesktop.exe sites runtime
TrackContentDesktop.exe browser cdp
TrackContentDesktop.exe sites open pexels
TrackContentDesktop.exe sites preflight C:\chemin\request.json
TrackContentDesktop.exe sites submit C:\chemin\request.json
TrackContentDesktop.exe sites task request-123
TrackContentDesktop.exe sites pause request-123
TrackContentDesktop.exe sites resume request-123
TrackContentDesktop.exe sites cancel request-123
```

La version 1 de la demande est strictement typée et refuse les champs inconnus :

```json
{
  "schema_version": 1,
  "request_id": "pexels-search-001",
  "project_id": "project-id-existant",
  "provider": "pexels",
  "action": "media.search",
  "params": {
    "media_type": "videos",
    "query": "forêt brumeuse",
    "per_page": 20,
    "page": 1
  }
}
```

Pour télécharger un média, fournir une autre demande `media.download` dont `params` porte `source_request_id` (l’identifiant de la recherche terminée) et `media_id` (un identifiant de ses résultats). Une recherche et un téléchargement restent associés au même `project_id` et au même fournisseur. Les demandes sont idempotentes par `request_id` : réutiliser cet identifiant avec un contenu différent est refusé.

`sites open <provider>` dépose une demande dans SQLite. Elle attend l’ouverture de l’application; la GUI bascule alors vers le fournisseur demandé. La commande ne lance pas un deuxième navigateur.

## File, ressources et sorties

- Les tâches sont conservées en SQLite. La GUI les réclame dans une transaction atomique et limite l’exécution à la session unique de l’écran Sites.
- Les appels API et téléchargements passent par le superviseur Node et `tools/resource-scheduler.mjs` : budget estimé de 512 Mio, un fil CPU et verrou `sites-media-session`.
- Les tâches API sûres peuvent reprendre après interruption. Une opération distante incertaine est marquée pour vérification et ne repart pas automatiquement.
- Pendant un téléchargement API, le statut de tâche met à jour les octets reçus et, quand le serveur en fournit une, la taille totale. Les recherches réseau restent signalées par leur état de tâche, sans pourcentage simulé.
- Le téléchargement d’API est limité à 1 Gio, n’accepte que HTTPS et les hôtes média allowlistés de Pexels/Pixabay, contrôle les redirections, le type MIME et la taille, supprime les fichiers partiels et calcule SHA-256. Après une fermeture entre le renommage du média et l’écriture SQLite, la reprise rehash le fichier final avant de l’enregistrer, sans le redemander à l’API; les `.part` abandonnés sont nettoyés.
- La fin de tâche, le reçu JSON, l’opération et l’artefact sont inscrits ensemble. Les fichiers sont rangés sous `%USERPROFILE%\.track-content\TrackContent\Desktop\artifacts\sites\<empreinte-du-projet>\<tâche>`. Les références restent attachées au projet d’origine. Les aperçus, copies de chemin et exports disponibles utilisent les surfaces natives d’artefacts déjà présentes.
- La qualité est explicitée par résultat : `original` pour l’original de la photo Pexels; `best_available` quand l’API fournit seulement le meilleur fichier disponible ou une sélection de qualité maximale.

## Statuts et diagnostic

Le catalogue expose les capacités encore indisponibles comme telles. Les tâches peuvent signaler notamment : clé absente ou refusée, quota/limite atteint, adaptateur non vérifié, génération échouée, téléchargement interrompu, tâche mise en pause ou annulation demandée. Les erreurs réseau ne contiennent pas de clé.

La validation des parcours réels Meta AI, Flow et Vids exige une session utilisateur et n’a pas été effectuée par les tests locaux. Ils ne doivent donc pas être déclarés opérationnels, et aucun crédit de génération n’est consommé pendant le précontrôle.

## Audit du gestionnaire de favoris — 8 octobre 2026

Le chargement des favoris garde maintenant son erreur jusqu’à une nouvelle tentative explicite. Si la base ne répond pas ou contient un réglage illisible, l’ajout par étoile et l’édition dans le gestionnaire restent suspendus; les favoris ne peuvent donc pas être remplacés par erreur par une liste incomplète. La navigation par adresse reste disponible. Les raccourcis de saisie `hôte:port` acceptent également des noms simples tels que `localhost:3000` et `intranet:8080`.

Les surfaces `gui-diagnostics` `sites-favorites-manager` et `sites-favorites-error` affichent le gestionnaire normal puis cet état dans de vraies fenêtres natives avec un profil isolé, sans toucher au profil Desktop de l’utilisateur. Les captures visuelles et les résultats Cargo sont consignés dans le [rapport de validation](desktop-hybrid-validation.md).
