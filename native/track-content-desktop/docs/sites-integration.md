# Sites et médias dans Track Content

## État du parcours actuel — 10 octobre 2026

**Le rattachement de Chrome par SetParent est abandonné.** Les nouvelles captures utilisateur montrent deux barres de navigateur, une grande marge grise et un rendu décalé; l'utilisateur rapporte que la frappe et le copier-coller ne fonctionnent pas. L'ascendance HWND du prototype ne suffisait pas à qualifier son utilisation.

Sites utilise désormais un composant public **CEF 154.0.34 / Chromium 154.0.8037.98, en Chrome style**. CEF crée lui-même une BrowserView dans le parent natif via WindowInfo::set_as_child; son implémentation Chrome child window n'ajoute pas de toolbar Chrome. Track Content garde ses favoris, son adresse et ses commandes. Les modes de connexion et de médias, le sélecteur et les reçus d'import restent raccordés au projet actif. La maquette et la comparaison code/captures sont dans [la proposition du navigateur unique](../../../design/native-desktop-mockups/sites-browser-2026-10-09/README.md).

La coque eframe/egui reste native et les outils locaux /tools conservent Wry/WebView2. Il n'y a ni réécriture React du bureau, ni extension compagnon nécessaire, ni ouverture silencieuse de Chrome externe en cas d'erreur CEF.

## Connexion Google Flow — parcours ajouté le 9 octobre 2026

Le refus initial Google dans WebView2 est documenté par [Microsoft](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#google-authentication). Les captures utilisateur montrent aussi Flow connecté dans Codex : il ne faut donc pas généraliser ce refus à tous les moteurs intégrés. Elles ne prouvent pas une connexion dans Track Content avec CEF. L'[aide Google](https://support.google.com/accounts/answer/7675428?co=GENIE.Platform%3DDesktop&hl=en) cite également des restrictions pour CEF; le remplacement du moteur ne constitue pas une garantie d'authentification.

- **Ouvrir**, **Ouvrir le site** et **Aller** demandent une navigation au composant CEF existant. Ils ne relancent pas une seconde fenêtre ni un nouvel onglet Chrome. Tous les domaines HTTP/HTTPS restent accessibles. Le gestionnaire interne d'extensions est accessible via chrome://extensions/; CEF Chrome style fournit un sous-ensemble de fonctions d'extensions, et les extensions particulières doivent être évaluées individuellement. La saisie, le collage et l'ouverture du gestionnaire restent à vérifier dans la fenêtre.
- Le clavier, l'IME, l'édition et le presse-papiers suivent le chemin natif CEF/Chromium. Aucun réacheminement de frappes en JavaScript, recadrage de toolbar Chrome ou SetParent sur une fenêtre Chrome existante ne demeure. Le code corrige ainsi le rattachement qui perdait le focus; il ne prouve pas encore le résultat interactif.
- Le composant est dans browser-runtime/, avec trois responsabilités séparées : contrat JSON, transport privé et hôte CEF. L'hôte est lancé via le bootstrap fourni par CEF, avec sandbox actif. Il est un processus enfant de Track Content et crée une vraie vue enfant par l'API du SDK. [CEF documente cette intégration native et ses styles](https://github.com/chromiumembedded/cef/blob/master/docs/general_usage.md); [l'implémentation officielle Chrome child window](https://github.com/chromiumembedded/cef/blob/master/libcef/browser/chrome/views/chrome_child_window.cc) gère BrowserView, fenêtre et focus.
- Le profil persistant est **Desktop/cef-browser/profile**. Les anciens profils **Desktop/flow-browser/chrome** et edge sont conservés. Ils ne sont ni migrés ni lus pour récupérer des cookies ou mots de passe. Une première connexion manuelle est nécessaire dans le profil CEF.
- Au premier lancement, le mode connexion n'active pas CDP et n'exécute aucun script de page. L'humain saisit ses identifiants et sa double authentification dans le site.
- **Commencer la sélection** ferme normalement le composant, attend sa sortie et rouvre le même profil CEF avec CDP loopback; le sélecteur démarre automatiquement après le redémarrage du profil. **Connexion Google** rouvre le profil sans contrôle de page. Une fermeture en attente est signalée; aucun navigateur personnel n'est fermé ou tué. Le contrôleur ne scripte pas accounts.google.com.
- Les fenêtres secondaires de sites gardent leurs relations JavaScript opener, mais CEF les crée dans le même parent et le même rectangle. La page précédente est masquée et réapparaît lorsque le popup se ferme. Les dialogues natifs restent ceux du composant.
- Le shell transmet le rectangle egui converti en DIP au composant. `browser-runtime/src/placement.rs` applique position et taille ensemble, en pixels client Win32 et sur le thread UI CEF, après vérification du PID et du parent. L’ancien appel `CefWindow::set_bounds`, suivi d’une correction asynchrone par le shell, a reproduit un contenu blanc malgré des bornes finales correctes. Cette double écriture est retirée. Le chemin suit [l’exemple Windows CEF](https://github.com/chromiumembedded/cef/blob/master/tests/cefclient/browser/browser_window_std_win.cc). `browser cdp` compare encore les bornes demandées et mesurées (`embedding.placement_verified`); ce champ ne valide pas les pixels. Le [rapport du rendu blanc](../../../memory/2026-10-10/desktop-cef-white-render.md) conserve la reproduction et les captures avant/après.
- Quand l’écran **Sites et médias** est actif, il reste l’unique propriétaire de la vue navigateur. Le dock Navigateur ne crée pas une seconde barre ni un second rectangle CEF sur cet écran. Les autres écrans peuvent toujours utiliser le navigateur compact du panneau droit.
- Le lien de commandes est loopback, à port dynamique et jeton de session aléatoire. Il ne reçoit ni identifiant Google, ni cookie, ni code de double authentification. Les fichiers de configuration et de session sont bornés; le verrou OS empêche deux fenêtres natives d'utiliser le même profil.
- **browser cdp** expose Outils web et la surface chrome_sites; l'ancien endpoint Sites WebView2 n'est plus répertorié. Il distingue le mode manuel et le mode média, vérifie PID, date de création, chemin d'exécutable et parent de la vue, puis rapporte son placement réel. `embedding.verified` prouve uniquement l'identité et le parent; `embedding.placement_verified` compare les bornes réelles à celles demandées. Ni l'un ni l'autre ne prouve le compte ou la saisie. `google_sign_in_verified` et `input_live_verified` restent false sans qualification humaine.
- Une page de refus Google produit un statut explicite. Aucun user-agent, signal d'automatisation ou sandbox n'est modifié pour forcer la connexion.

### Runtime, construction et état des preuves

Le composant est gratuit et repose sur le [cef-rs public](https://github.com/tauri-apps/cef-rs). Le script **node native/track-content-desktop/browser-runtime/build.mjs** vérifie le SDK public, prend le bail de 4096 Mio / deux threads et le verrou Cargo partagé, compile et installe le bootstrap, la DLL cliente, les ressources et les crédits CEF sous **native/track-content-desktop/runtime/cef/154.0.34**. Le cache court **.tmp/cef** reste dans le dépôt existant : il évite une erreur MSVC sur les longs noms de fichiers objets. L'archive officielle est vérifiée par le downloader cef-rs. [CEF explique pourquoi le bootstrap est nécessaire au sandbox Windows](https://github.com/chromiumembedded/cef/blob/master/docs/sandbox_setup.md). L'assembleur exige et copie cette version du runtime sans son cache de compilation. Le logiciel ne télécharge pas de moteur à l'ouverture d'un site. La signature et un paquet distribué restent à qualifier.

Le runtime Owl observé dans les fichiers de programme Codex n'est pas traité comme un SDK public disponible. Aucun binaire ou code privé de Codex n'est repris. La connexion OAuth propre à une application ne fournirait pas la session web Flow.

La compilation, les fichiers installés et le diagnostic CLI sont des preuves distinctes d'un usage réel. La nouvelle vue, la frappe française, Ctrl+C/Ctrl+V, le collage via menu, le retour du focus entre adresse et page, les changements de DPI, les fenêtres de connexion, Google Flow et un import réel doivent encore être observés. Les API natives de contrôle de cette conversation sont désactivées; aucun succès de ces parcours ne peut être déduit d'une compilation. Aucun test ajouté ou exécuté sans demande utilisateur.

## Sélection et médias du projet

1. Sélectionner un projet natif, ouvrir Google Flow et se connecter dans cette page.
2. Cliquer sur **Commencer la sélection**. Le navigateur redémarre dans le même profil, conserve la session Flow et active le sélecteur automatiquement. Cliquer sur plusieurs images/vidéos visibles; recliquer retire une sélection. **Terminer la sélection** rend la navigation du site disponible et conserve les médias choisis. Le logiciel ajoute un contour vert et un compteur.
3. **Importer (N)** récupère les sources affichées via le réseau du navigateur connecté. Le lot conserve l’identifiant et la révision du projet au moment du clic.
4. Pour un original, une source blob ou une vidéo segmentée, utiliser le téléchargement du site. Le contrôleur associe le fichier au projet lié au navigateur au début du téléchargement, puis importe le fichier complet. Les ZIP sont lus et leurs médias sont enregistrés au même projet. Flow documente ses [téléchargements de projet, collection et vidéos](https://support.google.com/flow/answer/16935308?co=GENIE.Platform%3DDesktop&hl=en); ces commandes restent utilisables.

Le sélecteur générique est limité à 100 médias. Il lit les images, vidéos et fonds CSS simples. Les iframes, canvas, formats non reconnus, contenus chiffrés et originaux absents de la source affichée exigent le téléchargement du site ou peuvent rester indisponibles. La qualité displayed_source est distinguée de site_download; aucune vignette n’est annoncée comme original.

Les imports utilisent les artefacts et opérations natifs existants dans une transaction à révision vérifiée. Les fichiers et reçus sont rangés dans **Desktop/artifacts/sites/empreinte-du-projet/opération**. Aucun identifiant de production ni brouillon CapCut n’est créé ou renommé. Un changement de projet remet la sélection à zéro; un import lancé conserve sa cible. Une révision périmée ou un projet archivé refuse la publication tout en conservant les médias et le reçu. Le catalogue natif propre est invalidé après import; un catalogue modifié par l’utilisateur est préservé.

Les limites sont 1 Gio par fichier, 2 Gio par lot, 1 000 entrées par ZIP et 100 médias. Les chemins ZIP ne deviennent jamais des chemins de sortie; les liens symboliques sont refusés. Le travail se fait hors du fil GUI. Les téléchargements ont un reçu durable, repris au démarrage du contrôleur; leur identité d’opération reste stable et leurs fichiers sont rehashés avant un rejeu. Les fichiers partiels ne sont pas publiés. Les erreurs d’import partiel sont conservées dans l’opération.

## Hôte WebView2 historique et outils web

- Wry 0.57.0 héberge WebView2 dans la zone réservée par egui. La vue est construite et redimensionnée depuis le fil GUI; le profil, l’historique et les tâches sont conservés localement.
- CDP est toujours activé sur chaque WebView2. Les agents obtiennent le point local dynamique avec `browser cdp` puis peuvent utiliser le protocole complet pour naviguer, inspecter et exécuter des scripts dans la page.
- Les navigations manuelles WebView2 acceptent tout domaine en HTTP ou HTTPS, y compris les redirections de connexion vers un autre domaine. Les autres schémas et les URL contenant des identifiants sont refusés. Les fenêtres séparées WebView2 sont refusées et signalées; la WebView reste une vue unique. Toute navigation de page différente de la navigation demandée suspend les actions automatisées; une reprise future devra vérifier de nouveau son contexte. Les navigations effectuées à l’intérieur de WebView2 ne sont pas redirigées silencieusement vers Chrome; le parcours Flow est sélectionné par un favori ou une destination native.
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

`sites open <provider>` dépose une demande dans SQLite. Elle attend l’ouverture de l’application; la GUI bascule alors vers le fournisseur demandé dans le composant CEF existant. La commande seule ne démarre pas de navigateur supplémentaire.

## File, ressources et sorties

- Les tâches sont conservées en SQLite. La GUI les réclame dans une transaction atomique et limite l’exécution à la session unique de l’écran Sites.
- Les appels API et téléchargements passent par le superviseur Node et `tools/resource-scheduler.mjs` : budget estimé de 512 Mio, un fil CPU et verrou `sites-media-session`.
- Les tâches API sûres peuvent reprendre après interruption. Une opération distante incertaine est marquée pour vérification et ne repart pas automatiquement.
- Pendant un téléchargement API, le statut de tâche met à jour les octets reçus et, quand le serveur en fournit une, la taille totale. Les recherches réseau restent signalées par leur état de tâche, sans pourcentage simulé.
- Le téléchargement d’API est limité à 1 Gio, n’accepte que HTTPS et les hôtes média allowlistés de Pexels/Pixabay, contrôle les redirections, le type MIME et la taille, supprime les fichiers partiels et calcule SHA-256. Après une fermeture entre le renommage du média et l’écriture SQLite, la reprise rehash le fichier final avant de l’enregistrer, sans le redemander à l’API; les `.part` abandonnés sont nettoyés.
- La fin de tâche, le reçu JSON, l’opération et l’artefact sont inscrits ensemble. Les fichiers sont rangés sous `%USERPROFILE%\.track-content\TrackContent\Desktop\artifacts\sites\<empreinte-du-projet>\<tâche>`. Les références restent attachées au projet d’origine. Les aperçus, copies de chemin et exports disponibles utilisent les surfaces natives d’artefacts déjà présentes.
- La qualité est explicitée par résultat : `original` pour l’original de la photo Pexels; `best_available` quand l’API fournit seulement le meilleur fichier disponible ou une sélection de qualité maximale.

## Statuts et diagnostic

### Régression du dock droit — 10 octobre 2026

Le dock Navigateur utilise la largeur extérieure réellement disponible pour son champ d’adresse; les marges du texte et le bouton Aller ne peuvent plus faire croître le panneau à chaque frame. Les bornes de persistance du dock sont de 260 à 840 points, avec un minimum de 330 pour un hôte terminal partagé. La vue Infos projet conserve un plafond visuel de 420. Le shell enregistre seulement les glissers de la poignée; winit possède la capture souris Windows, sans capture supplémentaire dans Sites.

Les builds de diagnostic (`--features gui-diagnostics`) ajoutent `--gui-dock-resize-check <rapport.json absolu sous work/>`. Cette commande exige un profil Desktop neuf sous `work/` et son `LOCALAPPDATA` isolé. Elle ouvre une page loopback avec CEF, injecte des événements egui déterministes dans le vrai shell, vérifie séparément la capture winit par messages Win32, mesure les bornes HWND et relit la largeur depuis SQLite. Elle effectue ensuite 240 mouvements continus, surveille les retours hors panneau entre frames et capture les pixels de l’écran incluant Chromium (initial.png, released.png, stress.png). Le centre du viewport doit garder la couleur réelle de la page locale; la fenêtre doit être visible et non masquée pendant ce contrôle GDI. Elle ferme sa fenêtre après un rapport de succès ou d’échec; aucun événement d’approbation n’est créé. Les comptes rendus du [splitter](../../../memory/2026-10-10/desktop-right-panel-resize.md) et du [rendu](../../../memory/2026-10-10/desktop-cef-white-render.md) conservent les preuves et la limite concernant un essai physique dans Flow.

Le catalogue expose les capacités encore indisponibles comme telles. Les tâches peuvent signaler notamment : clé absente ou refusée, quota/limite atteint, adaptateur non vérifié, génération échouée, téléchargement interrompu, tâche mise en pause ou annulation demandée. Les erreurs réseau ne contiennent pas de clé.

La validation des parcours réels Meta AI, Flow et Vids exige une session utilisateur et n’a pas été effectuée par les tests locaux. Ils ne doivent donc pas être déclarés opérationnels, et aucun crédit de génération n’est consommé pendant le précontrôle.

## Audit du gestionnaire de favoris — 8 octobre 2026

Le chargement des favoris garde maintenant son erreur jusqu’à une nouvelle tentative explicite. Si la base ne répond pas ou contient un réglage illisible, l’ajout par étoile et l’édition dans le gestionnaire restent suspendus; les favoris ne peuvent donc pas être remplacés par erreur par une liste incomplète. La navigation par adresse reste disponible. Les raccourcis de saisie `hôte:port` acceptent également des noms simples tels que `localhost:3000` et `intranet:8080`.

Les surfaces `gui-diagnostics` `sites-favorites-manager` et `sites-favorites-error` affichent le gestionnaire normal puis cet état dans de vraies fenêtres natives avec un profil isolé, sans toucher au profil Desktop de l’utilisateur. Les captures visuelles et les résultats Cargo sont consignés dans le [rapport de validation](desktop-hybrid-validation.md).
