# Export local exact d’un projet CapCut — 10 septembre 2026

**Mise à jour du 11 septembre : le MP4 natif de `1-ready` a été obtenu sur une copie protégée et est disponible dans l’interface.** Voir la [résolution et ses preuves](../2026-09-11/capcut-native-export-1-ready.md). Les blocages décrits ci-dessous conservent l’historique des essais antérieurs.

## Contexte

L’outil navigateur devait récupérer localement le résultat exact d’un projet CapCut, sans abonnement, sans ouverture de CapCut et sans modifier le brouillon. Le projet de preuve est `1-ready` (`draftId` `136166FB-5F03-4ae6-BC52-56A12A9EAFE7`), mais la solution doit rester valable pour les futurs brouillons découverts dans la bibliothèque locale.

## Symptôme observé

Le brouillon `1-ready` est lisible localement : 64,933 s, 1080×1920, 30 fps, 17 plans vidéo, 23 textes, 1 piste audio et 7 fichiers sources. Le pré-contrôle détecte un effet visuel CapCut, un modèle de texte et une animation active. La présence locale de ces ressources ne permet pas, à elle seule, de conclure qu’elles sont Pro ou gratuites. Une reconstruction FFmpeg peut produire un MP4 lisible, mais elle ne restitue pas exactement ces fonctions et ne répond donc pas à la demande d’export.

## Cause confirmée

- Les sondes natives locales chargent `videoeditor.dll` et `lyra_cli_client.dll` sans lancer `CapCut.exe`.
- L’API CLI embarquée accepte la syntaxe `draft export`, mais les instances créées dans le mode de session externe renvoient `command is not supported in external session sid mode` pour l’export de brouillon ; les variantes de création testées (kinds 0 à 8 et options équivalentes) ne changent pas ce mode.
- Les appels de session natifs ouvrent une session vide ; ils ne chargent pas le `draft_content.json` local comme une séquence `IVESequence` prête à rendre.
- Le moteur de rendu exact exige donc un état CapCut initialisé qui n’est pas exposé par le service local actuel. L’erreur de session survient avant tout contrôle démontré du statut Pro de `LUCK` ; aucun verrouillage Pro n’a été confirmé par ces sondes.

## Vérification native d’export avec `1-ready` ouvert

- Le 10 septembre, la fenêtre native CapCut a été retrouvée automatiquement par son grand `Qt622QWindowIcon`; elle affichait bien le projet `1-ready`, sa timeline et sa piste de narration. Le projet n’était donc pas absent du poste.
- Un clic sur le bouton natif « Exporter » a ouvert le garde-fou CapCut. Le message listait quatre entrées « Légendes automatiques » dans les fonctionnalités CapCut Pro et empêchait l’export avant l’ouverture d’un rendu.
- Le bouton « Obtenir gratuitement la version Pro » n’a pas donné un droit local immédiat : il ouvre une page d’invitation indiquant qu’un essai de 7 jours est accordé aux amis qui installent et lancent CapCut. Aucun paiement ni carte n’a été engagé.
- Cette preuve ne permet pas de conclure que `LUCK` est Pro. Elle établit en revanche que, pour `1-ready`, l’entitlement des légendes automatiques bloque l’export natif exact dans l’état actuel du compte CapCut.

## Vérification avec CapCut déjà ouvert

- CapCut 9.5.0.4035 était déjà en cours d’exécution lors du contrôle, sans avoir été lancé par l’outil navigateur.
- La fenêtre principale portait seulement le titre `CapCut` et les fichiers de `1-ready` n’avaient pas été réécrits depuis 09:09, alors que l’instance observée avait démarré à 18:51. Rien ne prouve donc que cette instance avait chargé la timeline `1-ready`.
- Le cache de pré-rendu par brouillon `Cache/segmentPrerenderCache/136166FB-5F03-4ae6-BC52-56A12A9EAFE7` existe, mais contient 0 fichier et 0 octet.
- Le cache de pré-rendu par timeline `Cache/prerender/3F32911D-DC73-4e4a-8E19-209A19218343` existe également, mais contient 0 fichier et 0 octet.
- Le processus principal écoute sur `127.0.0.1:7263`, mais une requête HTTP locale n’a renvoyé aucun en-tête ni contenu avant expiration. Ce port ne constitue donc pas une API HTTP navigateur prouvée et ne permet pas de joindre la timeline active.
- Conclusion vérifiée pour l’état actuel : ouvrir CapCut ne suffit pas à rendre l’export exact disponible depuis le navigateur, et les caches présents ne contiennent aucun rendu récupérable de `1-ready`.

## Données réellement sauvegardées localement

- Le montage n’est pas perdu : `draft_content.json` conserve une timeline de 64,933 s en 1080×1920 à 30 fps, 17 références vidéo, 24 textes, 1 audio, 18 réglages de vitesse et les transformations des segments.
- Les sept fichiers sources uniques, la narration, les textes et leurs minutages sont présents sur le disque.
- Les ressources du titre `LUCK` sont également présentes : police locale, modèle `Readble EN Bold Text Blue Glow Style`, effet de texte et scripts/scène de l’animation d’entrée.
- Ce titre occupe 3 s, de 2,566 s à 5,566 s. Son animation d’entrée dure 1,566 s. Le brouillon le marque explicitement `is_pre_rendered: false` : CapCut conserve donc la recette et les ressources, pas les images finales calculées.
- Les 23 sous-titres de la piste principale référencent des conteneurs d’animation vides. `LUCK` est la seule ressource textuelle complexe actuellement observée, mais son statut gratuit/Pro n’a pas été établi par les sondes locales. Reproduire son apparence avec un autre moteur resterait de toute façon une reconstruction non certifiable comme export CapCut exact.

## Résolution appliquée

- Le service reste générique : il découvre les brouillons par `draftId`, lit leurs fichiers locaux et audite la timeline sans chemin codé pour `1-ready`.
- Le mode `recovery` a été supprimé du parcours utilisateur et rejeté côté service. Il ne peut plus transformer un effet, un modèle, une animation ou un autre élément en approximation FFmpeg.
- Le pré-contrôle force `ready: false` tant que le moteur CapCut exact n’est pas disponible et affiche la cause technique. `startCapcutExport` et le job de rendu refusent également toute sortie de remplacement.
- Le plan local compte désormais automatiquement les matériaux `subtitle` portant un `recognize_task_id` et les signale comme « légendes automatiques issues de la reconnaissance CapCut » avant tout lancement. Cette détection est générique pour les futurs brouillons et ne modifie jamais leur JSON.
- L’interface indique « Exact uniquement », ne propose plus de sélecteur de récupération et ne lance jamais CapCut.

## Prévention

Ne jamais présenter une reconstruction FFmpeg comme un export CapCut exact. Ne jamais remplacer, supprimer, simplifier ou cacher un élément du montage pour rendre un bouton disponible. Toute nouvelle voie de rendu doit d’abord prouver qu’elle utilise le moteur CapCut exact avec la timeline locale courante ; sinon elle doit rester bloquée et expliquer pourquoi. Conserver les projets futurs génériques via leur `draftId` et ne jamais modifier le brouillon source.

## Validation

- Les tests de contrat de l’export local passent : 8/8.
- `pnpm run typecheck` passe sans erreur.
- `pnpm run build` passe avec les cinq environnements Vinext.
- Les sondes natives et la CLI locale ont été exécutées sans modifier `1-ready` et sans produire de MP4 présenté comme exact.
- Le scénario « CapCut déjà ouvert » a été piloté uniquement jusqu’au contrôle d’entitlement : la timeline réelle est visible, puis le garde-fou Pro bloque l’export sur les légendes automatiques. Aucun fichier de sortie n’a été annoncé comme réussi.
- Les deux répertoires de pré-rendu associés à `1-ready` restent vides; ils ne fournissent donc toujours aucune vidéo récupérable.

## Complément — transfert gratuit des légendes

Le service expose maintenant `/api/capcut/export/projects/:draftId/captions.srt`. Il lit la timeline locale sans l’écrire, extrait uniquement les segments de texte portant le signal de reconnaissance automatique et renvoie un SRT standard. Pour `1-ready`, 23 légendes sont exportées avec leurs minutages ; le fichier peut être importé dans une copie du projet via CapCut Desktop/Web, conformément à la fonction officielle d’import de sous-titres. Le texte et les intervalles sont conservés, mais le style visuel exact des légendes doit être contrôlé dans CapCut. Cette voie ne contourne pas l’entitlement et ne garantit donc pas le même verdict Pro ; elle fournit une reprise gratuite et vérifiable lorsque l’import est accepté.

## Limites / risques

Le résultat exact demandé reste bloqué pour `1-ready` tant que l’autorisation native des légendes automatiques n’est pas présente. Une analyse des exports de `videoeditor.dll` révèle une piste native distincte de la CLI externe : `NewVEWrapper::export_start`, `ExportClient::exportStart`, `prepareExportResources`, `getUnprerenderedSegment`, `getRenderFileList` et `startPrerender` sont présents dans le binaire local; leur présence ne prouve ni le chargement d’un brouillon réel ni la possibilité légitime de franchir l’entitlement. Cette voie ne doit pas appeler `set_export_exempted`, modifier un indicateur VIP ou contourner un abonnement. Un futur mode de récupération par cache ne pourra être déclaré exact que s’il prouve une couverture image et audio continue de toute la timeline, une fraîcheur liée à l’empreinte du brouillon courant et un assemblage sans réencodage; les caches vides, partiels ou anciens restent bloquants. Toute sortie FFmpeg est une reconstruction et ne doit pas être utilisée comme preuve de fidélité.
