# Précontrôles B-roll et réparation du registre CapCut

## Contexte

Le 12 octobre 2026, vérification de bout en bout du parcours média destiné aux futurs agents Track Content, puis correction des blocages locaux détectés. Le sujet d’essai est une maison en bois dans une forêt; les demandes utilisent le projet déjà lié « Maison dans la forêt ».

## Symptôme observé

| Cas testé | Précontrôle réel | Résultat observable |
|---|---|---|
| Pexels — vidéo, `wood cabin construction forest` | Bloqué : clé API Pexels absente | Aucune requête de recherche ni vidéo retournée. |
| Pexels — photo, `modern wood cabin forest exterior` | Bloqué : clé API Pexels absente | Aucune requête de recherche ni photo retournée. |
| Pixabay — vidéo, `wood cabin construction forest` | Bloqué : clé API Pixabay absente | Aucune requête de recherche ni vidéo retournée. |
| Pixabay — photo, `modern wood cabin forest exterior` | Bloqué : clé API Pixabay absente | Aucune requête de recherche ni photo retournée. |
| YouTube / Clip.Cafe avec `media.search` | Fournisseur Sites inconnu | Aucun adaptateur API correspondant dans le catalogue. |
| Repérage Web dans Sites | `chrome_sites`: `browser_not_running`, sans endpoint; `sites open pexels` a renvoyé `waiting_for_desktop` | La demande d’ouverture n’a pas démarré la surface CEF; aucune page consultée. |
| Transcription YouTube distante | Non exécutée | `speech.analyze` est limité à une source vidéo locale choisie dans le brouillon CapCut lié; aucune URL distante n’est acceptée. |

Le catalogue affiche Pexels et Pixabay avec `ready: true` et `available_with_api_key`. Ce statut confirme que les adaptateurs existent; il ne signifie pas qu’une clé est enregistrée. Le précontrôle de chaque demande a bien arrêté le flux avant un appel réseau. **Aucun B-roll n’a été recherché, téléchargé ou ajouté au projet pendant cet essai.**

## Cause confirmée

- Pexels et Pixabay sont les seuls fournisseurs d’acquisition API présents dans le catalogue Sites. Les clés correspondantes ne sont pas disponibles dans le Gestionnaire d’informations d’identification Windows.
- YouTube et Clip.Cafe ne sont pas des fournisseurs API Sites. Le repérage contrôlé par page nécessite la surface CEF `chrome_sites` active en mode média; cette surface n’était pas démarrée.
- Le registre signalait aussi une divergence de titre pour le brouillon CapCut du projet `00000009`, et le statut SQLite reflétait cette divergence.
- Les scripts d’audit et d’attachement du registre validaient la route `/health` complète du serveur Paroles. Ce contrôle lance des sondes synchrones Whisper, FFmpeg et d’outils optionnels; le contrôle `canRun` du détecteur visuel n’avait pas de délai maximal. Cette charge audio ne devait pas bloquer la vérification de l’API CapCut.

## Résolution

- Le script `project:capcut-title` a été prévisualisé, puis appliqué après confirmation des identifiants exacts et de la fermeture de CapCut. Le titre du brouillon a été réaligné sur `Une minute pour commencer`; le `projectId`, le `draftId` et la timeline n’ont pas changé. Les deux fichiers de métadonnées modifiés sont sauvegardés sous `work/capcut-title-reconcile/94D1C057-99FA-46FE-BF50-E5D052FBC705/5587bd68-6a68-43df-950b-a9793e8d5fb4/`.
- Le détecteur visuel borne désormais sa sonde d’exécution à 5 secondes.
- Le serveur Paroles expose `/health/liveness`, une vérification légère de présence de l’API CapCut, distincte des diagnostics audio complets. Le précontrôle des services et l’audit du registre utilisent ce signal léger.
- Le serveur local 8789 a été redémarré par le superviseur Track Content pour charger le nouveau contrat. La première invocation du lanceur a refusé deux chemins de journal identiques; le redémarrage a réussi après séparation des journaux stdout/stderr. Les journaux restent dans `C:\Users\kevin\.track-content\TrackContent\Desktop\logs\broll-service-restart-20261012-101235.*.log`.
- Le guide média distingue maintenant l’état de l’adaptateur du précontrôle d’identifiants et lie ce compte rendu.

## Prévention

- Lire `sites catalog`, puis lancer `sites preflight` avec le projet actif avant toute recherche. N’utiliser `sites submit` qu’après un précontrôle réussi; un refus de clé n’est pas une recherche sans résultat.
- Pour YouTube ou Clip.Cafe, lancer `browser cdp` et poursuivre seulement si `chrome_sites` est `available` avec un endpoint en mode média. `sites open` met une demande en file mais ne démarre pas le navigateur.
- Garder la transcription pour des vidéos locales autorisées dans le brouillon CapCut lié. Ne pas scraper des sous-titres YouTube ni télécharger les fichiers de Clip.Cafe.
- Les opérations du registre vérifient la présence du serveur via `/health/liveness`; les diagnostics complets du moteur audio restent réservés aux fonctions qui en dépendent.

## Validation

- `project:capcut-title` aperçu : `preview`; application : `aligned`, 2 fichiers de métadonnées mis à jour avec sauvegarde.
- `pnpm run project:registry-audit` après correction : sortie `État: synchronisé`, 9 dossiers, 9 projets Studio/D1, 9 entrées SQLite Desktop et 27 brouillons CapCut inventoriés.
- `TrackContentDesktop.exe projects list` : 9 projets, `synchronization.verified: true`.
- `GET http://127.0.0.1:8789/health/liveness` : HTTP 200, réponse en 109 ms; le service de dossiers répond HTTP 200.
- `browser cdp` après redémarrage : `chrome_sites` reste `browser_not_running`; le téléchargement média demeure impossible dans cette session.
- Les précontrôles Pexels/Pixabay sont des appels réels à la CLI locale, mais ont été bloqués avant la requête fournisseur. Aucun quota n’a été consommé et aucun fichier média n’a été créé.

## Limites / risques

Il faut que l’utilisateur enregistre les clés API Pexels/Pixabay dans le Gestionnaire d’informations d’identification Windows via le panneau fournisseur Sites. Ne jamais demander ou consigner les valeurs dans le chat, les demandes JSON ou les journaux. Pour du repérage YouTube/Clip.Cafe, il faut aussi activer la surface Sites CEF en mode média, puis vérifier son endpoint CDP. Aucun résultat visuel ni fichier B-roll ne peut être montré tant que ces étapes ne sont pas satisfaites.


## Suite après autorisation explicite

Ce compte rendu décrit les précontrôles initiaux. Les téléchargements réels et l’export de transcription ont ensuite réussi par les parcours publics et le navigateur MCP : voir [les résultats et corrections](broll-real-acquisition-and-transcripts.md). Ne pas reprendre l’ancien état « aucun média » comme l’état final de la recherche.
