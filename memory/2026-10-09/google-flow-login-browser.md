# Google Flow, navigateur complet et médias du projet — 9 octobre 2026

## Demande et faits

La première capture montre Track Content Desktop et le refus Google « This browser or app may not be secure » dans son navigateur WebView2. La seconde montre une grille Flow connectée dans Chrome, avec des images et vidéos de construction. Cette seconde capture ne prouve pas une session du nouveau profil Track Content.

L’utilisateur délègue le choix technique, exige l’utilisation du site dans le logiciel, la sélection rapide de plusieurs médias et leur liaison au projet actif. Il précise ensuite qu’une extension compagnon est seulement un dernier recours et demande les capacités d’extension Chrome dans le logiciel.

## Cause et choix du premier prototype, ensuite rejeté

Microsoft confirme le blocage de l’authentification Google dans WebView2. Une application OAuth propre à Track Content ne fournirait pas la session web de Flow. Sources : [Microsoft](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#google-authentication), [Google](https://support.google.com/accounts/answer/7675428?co=GENIE.Platform%3DDesktop&hl=fr).

Le parcours choisi utilise Chrome installé, puis Edge en repli, avec un profil distinct persistant. Le navigateur reste un processus et une fenêtre Windows de premier niveau. Track Content en est propriétaire et synchronise sa position dans Sites; ce prototype ne prouve pas une intégration Chrome comme véritable composant enfant. Aucun SetParent, contournement de user agent, transfert de cookies personnels ou client OAuth fictif n’a été ajouté.

Connexion manuelle sans CDP, puis activation explicite du mode média avec CDP et le même profil. Le changement demande la fermeture normale et attend la fin du processus; il ne tue jamais Chrome. Un retour au mode connexion est proposé si Google exige une reconnexion. Le maintien de la session Google après ce changement reste inconnu.

Deux manifestes exploratoires d’extension avaient été créés; ils ont été retirés après la clarification utilisateur. Aucun hôte native messaging, enregistrement Windows ou installation d’extension n’a été effectué. Les extensions restent celles du navigateur installé, administrées dans son interface habituelle.

## Code livré

- Le cycle et le verrou de profil sont dans le module historique Sites/Flow; Win32, CDP, contrôleur, téléchargements/reprise, import, sélecteur JS, interface et découverte d’endpoint ont leurs modules propres.
- Toute destination HTTP/HTTPS native Sites choisit le navigateur complet. Les WebView2 historiques et Outils web conservent leurs profils et leur CDP permanent.
- Le logiciel propose sélection multiple dans la page, compteur et import des sources affichées. Les originaux, sources blob et vidéos segmentées utilisent le téléchargement du site.
- Les événements de téléchargement gardent leur projet cible; les fichiers complets et les médias d’archives ZIP sont publiés comme artefacts/opérations natifs. La révision du projet est vérifiée dans la transaction, sans mutation d’identité ni écriture CapCut.
- Limites : 100 médias, 1 Gio/fichier, 2 Gio/lot et 1 000 entrées ZIP. Les fichiers partiels, liens symboliques et chemins ZIP de sortie sont refusés; SHA-256 et reçus permettent un rejeu des téléchargements avec identité stable.
- La qualité distingue source affichée et téléchargement du site. Le sélecteur ne garantit pas les originaux, iframes, canvas, contenus chiffrés ou formats inconnus.
- Quatre lignes de raccordement initiales dans app.rs invalident le catalogue média propre après import; un catalogue modifié par l’utilisateur est conservé.
- Le catalogue garde Google sign-in et médias non qualifiés en usage réel. Les adaptateurs de génération Flow/Meta/Vids restent indisponibles.

Le [guide Sites](../../native/track-content-desktop/docs/sites-integration.md) contient le parcours courant et ses limites.

## Contrôles et limites de l’intervention

La première tranche sans CDP a passé cargo check et cargo build. La tranche média a rencontré une erreur de compilation de sérialisation de url::Url; l’URL est maintenant passée explicitement comme chaîne au protocole.

- Cargo build final, verrouillé et hors ligne, réussit sans avertissement avec le bail partagé (4 096 Mio, deux fils CPU, verrou du target natif). La compilation de la tranche complète annonce 3 min 21 s; une recompilation ciblée annonce 34,64 s. Ce sont les durées Cargo, pas la durée de la tâche.
- Le garde de projet à la réception des événements est aussi compilé : un début reçu pendant les appels réseau d’un autre import conserve immédiatement le contexte GUI; son traitement ultérieur ne reprend pas un projet changé.
- Le binaire debug a été mis à jour après les derniers modules. La lecture CLI browser cdp renvoie trois surfaces et observe maintenant le navigateur Chrome dédié en mode manuel, avec CDP désactivé. Cette lecture confirme l’identité du processus, pas la page connectée ni son placement.
- rustfmt ciblé, contrôle de syntaxe Node et git diff --check passent sur le périmètre modifié. Aucun test ajouté ou exécuté.

Les nouveaux modules ont été formatés avec rustfmt; le sélecteur JS passe le contrôle de syntaxe Node. Aucun test automatisé n’a été ajouté ni exécuté.

Une tentative d’ouverture de Flow via Start-Process URL a été rejetée par la politique d’exécution; elle n’a pas été reprise par une autre commande. Les outils de navigateur disponibles n’exposent pas Chrome et les API natives de contrôle d’écran sont désactivées. L’application puis le profil Chrome sont apparus pendant la demande de confirmation à l’utilisateur; aucune ouverture de remplacement n’a été exécutée par l’agent. Aucun identifiant n’a été saisi par l’agent et aucune importation réelle de média utilisateur effectuée. Les captures décrites ci-dessous ont ensuite remplacé la demande de confirmation.

L’audit du registre a relevé les 9 dossiers/projections, avec une divergence préexistante sur le projet 00000009 (titre/lien CapCut et motif manquant). Elle n’a pas été réparée dans cette tâche. Les travaux vidéo et d’interface déjà présents dans le dossier ont été préservés.

## Correction après les captures de comparaison avec Codex

L’utilisateur fournit quatre nouvelles captures. Les deux de Track Content montrent Chrome avec ses commandes de fenêtre, superposé au logiciel; l’une montre Flow connecté. Les deux de Codex montrent Google puis Flow connecté, avec des projets, dans un panneau intégré. Elles confirment la confusion entre propriétaire de fenêtre et parent de composant. Elles ne valident pas les imports ni le maintien de la session en mode média.

Cause de l’erreur : le prototype avait utilisé GWLP_HWNDPARENT pour un propriétaire de fenêtre de premier niveau. Le déplacement coordonné ne satisfaisait pas la demande d’intégration. La généralisation du refus WebView2 à tout moteur intégré était également trop large; les captures Codex l’infirment.

L’utilisateur autorise ensuite de remplacer WebView2, y compris par Owl si cette solution apporte le meilleur résultat. La lecture locale des fichiers de programme Codex 26.930.7945.0 confirme le runtimeName owl et Chromium 154.0.8037.98. Aucun cookie, mot de passe, compte ou profil Codex n’a été lu. La recherche officielle et la page navigateur OpenAI n’ont pas identifié de SDK Owl public réutilisable. Ce constat de recherche n’est pas une preuve absolue d’absence. Les limites d’extensions Electron et de connexion CEF ne permettent pas d’annoncer ces moteurs comme solution Google vérifiée.

Correction implémentée : nouveau module embed.rs, viewport natif enfant STATIC avec WS_CHILD/WS_CLIPCHILDREN/WS_CLIPSIBLINGS, transformation de la seule fenêtre Chrome vérifiée en enfant par SetParent, suppression des styles de cadre indépendant et géométrie relative au client du logiciel. Le viewport confine le rendu. Les modes DPI sont comparés avant attachement; un désaccord refuse l’intégration. Aucun user agent, signal d’automatisation ou sandbox Chromium n’est altéré. Le profil dédié et les imports précédents sont conservés.

Le fichier session.json passe à la version 3, avec lecture compatible des versions 1/2, parent/viewport HWND et aucun identifiant de compte. Le diagnostic browser cdp calcule chrome_sites.embedding.verified à partir de l’ascendance réelle et des styles WS_CHILD. Une fenêtre seulement propriétaire ne peut pas passer ce contrôle. La vérification d’ascendance ne garantit pas le rendu ou le compte Google. La restauration détache le navigateur avant de détruire le viewport et ne tue pas le processus. La fermeture brutale du parent et les fenêtres secondaires restent des limites à qualifier.

Les commandes natives Retour/Avancer/Recharger ont aussi une voie WM_APPCOMMAND en mode connexion, sans CDP ni scripts. Les interactions réelles de cette voie restent non observées. Le guide Sites distingue hébergement entre processus et SDK de navigateur; il ne présente pas cette solution expérimentale comme le meilleur résultat déjà obtenu.

La compilation initiale a révélé SetFocus importé depuis le mauvais namespace windows-sys. Les imports et les features Windows ont été corrigés. La compilation suivante ne signale plus d’erreur Rust, mais Cargo refuse de supprimer le binaire utilisé par la GUI (Access denied). Le seul ancien exécutable debug a donc été renommé en track-content-desktop.previous-before-browser-child.exe, dans le même target, avec chemins absolus vérifiés. Aucun processus ni téléchargement utilisateur n’a été arrêté et aucun dossier du dépôt n’a été dupliqué.

Reconstruction canonique terminée : cargo build --locked --offline réussit sans avertissement, avec le bail partagé de 4 096 Mio, deux fils CPU et le verrou target natif. Cargo annonce 20,86 s pour cette reconstruction. Le binaire debug canonique mesure 59 280 896 octets. rustfmt ciblé, syntaxe du sélecteur JS et diff check passent; aucun test ajouté ou exécuté. La lecture CLI depuis ce nouveau binaire détecte l’ancienne session Chrome manuelle avec embedding.verified: false, comme attendu pour la GUI encore ouverte. Aucun rendu du nouveau panneau ni nouvelle connexion n’est déduit de ces contrôles.

État de qualification : la nouvelle ascendance, le rendu, la connexion Google dans le viewport et les imports Flow ne sont pas encore observés. Les outils de cette conversation ne permettent pas le contrôle natif de l’application. La réouverture humaine est nécessaire pour appliquer le nouveau binaire au processus GUI; aucune connexion n’est annoncée comme résolue sur la seule base d’une compilation. Une demande de capture/état du panneau après réouverture a été envoyée, après préparation du binaire concret.

## Prévention

Ne pas présenter un lancement de navigateur ou une compilation comme une connexion Google réussie. Distinguer les relations Windows propriétaire et parent; qualifier l’intégration par son ascendance, son confinement et son interaction. Ne pas extrapoler un blocage WebView2 à tout Chromium intégré ni traiter un runtime privé observé dans un autre produit comme SDK disponible. Ne pas remplacer le contrôle natif demandé par une extension compagnon sans réexaminer la contrainte utilisateur. Le guide Sites est l’autorité du parcours; la consigne de bureau renvoie vers lui.

## Remplacement par une vraie vue CEF enfant — 10 octobre 2026

L’utilisateur a montré dans les captures que Chrome restait visiblement une fenêtre séparée posée sur le logiciel. L’ensemble de la toolbar Chrome doublait les commandes Sites; le décalage et la marge grise rendaient la vue étrangère au produit, et la frappe/copie-coller échouaient. Le prototype précédent utilisait `SetParent` sur la fenêtre Chrome existante. Sa relation HWND n’en faisait pas un contrôle navigateur intégré et ne gérait pas correctement l’entrée. **Cette approche a été retirée du code actif.**

La nouvelle voie construit un BrowserView **CEF Chrome style** directement sous le HWND natif avec `WindowInfo::set_as_child`. Elle conserve les boutons, l’adresse et les favoris natifs; aucun toolbar Chrome parallèle n’est créé. CEF est dans un processus enfant sandboxé avec le bootstrap officiel. Sites garde un profil dédié; l’activation explicite des médias ferme et rouvre ce même profil avec CDP loopback. La sélection, le téléchargement et l’import lié au projet utilisent les modules existants. Outils web garde sa WebView2. Owl n’a pas de SDK public réutilisable identifié; aucun code privé Codex n’est repris.

Le runtime public cef-rs 154.5.0+154.0.34 / Chromium 154.0.8037.98 compile et est copié sous `native/track-content-desktop/runtime/cef/154.0.34`, avec bootstrap, DLL, dépendances, locales, crédits et empreintes. L’assembleur exige ces fichiers et ne copie pas le cache SDK. Le premier build C++ depuis un chemin Cargo profond a rencontré MSVC C1083 sur un nom d’objet trop long; le target généré a été déplacé vers le cache `.tmp/cef` dans le même dépôt, ce qui permet la compilation. Les erreurs Rust des conversions CEF et l’import `eframe::egui` ont ensuite été corrigés; le build debug natif compilé est à jour.

La documentation CEF confirme des fonctionnalités du Chrome runtime, mais une compatibilité partielle d’extensions. L’adresse interne `chrome://extensions/` est conservée; elle ne qualifie pas à elle seule les installations ou extensions tierces. Les modes `browser cdp` gardent l’état de connexion Google fermé à CDP. Aucun compte, mot de passe, cookie Chrome/Codex ni code 2FA n’a été lu ou transféré.

**Toujours non observés :** le rendu CEF dans la vraie fenêtre, le focus, la frappe, l’IME, Ctrl+C/V, le collage par menu, une authentification Google Flow, l’installation d’une extension et un import média réel. Les contrôles disponibles ont permis compilation, formatage et lecture des métadonnées; les API natives de contrôle d’écran sont désactivées, donc aucune réussite de fenêtre ne peut être annoncée. Google avertit des restrictions pour certains navigateurs intégrés; la connexion doit être vérifiée avec l’utilisateur. Sources : [CEF Chrome runtime](https://github.com/chromiumembedded/cef/blob/master/docs/architecture.md), [CEF sandbox Windows](https://github.com/chromiumembedded/cef/blob/master/docs/sandbox_setup.md), [CEF intégration JavaScript/extensions M154](https://github.com/chromiumembedded/cef/blob/master/docs/javascript_integration.md), [aide Google](https://support.google.com/accounts/answer/7675428?hl=en-US).

## Reproduction et correction du placement HWND — 10 octobre 2026

**Correction ultérieure du même jour:** la réconciliation par le shell décrite dans ce relevé est remplacée après reproduction d’un écran blanc et de retours hors panneau pendant un glisser. Le thread UI CEF possède désormais la position et la taille; voir [les preuves avant/après](../2026-10-10/desktop-cef-white-render.md). Ce paragraphe conserve l’état historique, pas une prescription du chemin courant.

La capture utilisateur `codex-clipboard-031530e8-9dac-48b1-b452-c3cb80758465.png` montrait le document Flow décalé sur l’espace de travail, tandis que le viewport indiqué par les commandes natives restait vide. J’ai d’abord conclu à tort que transmettre les DIP egui directement à CEF suffirait. Sur le binaire alors compilé, `browser cdp` a mesuré une demande `(x=84,y=297,488×515)` mais un HWND enfant réel `(x=0,y=0,488×515)`, avec `placement_verified:false`. La page était bien une BrowserView CEF enfant; son origine native n’avait simplement pas suivi le panneau.

Le correctif dans `sites/flow_browser/embed.rs` conserve la conversion des coordonnées egui en DIP à partir du DPI parent. Après vérification que l’HWND appartient toujours au PID CEF attendu et reste enfant direct de la fenêtre Track Content, `windows.rs` réconcilie sa position et sa taille Win32 en pixels du client parent. Cette réconciliation s’exécute pendant l’affichage et à chaque changement de bornes. Le statut `browser cdp` compare ensuite les bornes HWND mesurées aux DIP demandés.

**Validation effectuée :** `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` et `cargo build --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussissent; `rustfmt --edition 2024 --check` réussit sur les trois fichiers Rust modifiés. Avant correction, le statut donnait `(0,0)`; après reconstruction, il donne `(84,297,488×515)` à la fois comme bornes demandées et réelles, `placement_verified:true`. La capture live du binaire corrigé est `C:\Users\kevin\AppData\Local\Temp\track-content-flow-after-fix.png`; elle vérifie visuellement l’écran Sites et médias principal, pas le dock compact à droite.

**Limites qui restent :** `input_live_verified:false` et `google_sign_in_verified:false`. La saisie, le focus, l’IME, le presse-papiers, le redimensionnement en direct du dock compact, l’authentification Google Flow et l’import de médias n’ont pas été validés par cette correction. Une preuve de géométrie ne prouve pas ces parcours.

## Diagnostic du dock côte à côte et capture de la souris

**Rectification du 10 octobre :** les explications de perte du glisser et de nécessité d’une capture supplémentaire ci-dessous étaient des hypothèses, pas des causes mesurées. Le test des contrôles réels reproduit désormais un débordement de la barre d’adresse même sans CEF, et winit 0.30.13 capture déjà la souris sur `WM_LBUTTONDOWN`. La capture ajoutée dans le shell a été retirée. Voir le [diagnostic et la correction du redimensionnement](../2026-10-10/desktop-right-panel-resize.md) pour les preuves et le statut actuel; la mesure ancienne de placement seule ne validait pas le glisser.

Lors des tentatives de réduction du dock droit hébergeant le navigateur, le panneau revenait systématiquement à sa largeur initiale pendant le glisser.
1. **Premier correctif (dégagement de ~7 px)** : un retrait de `resize_grab_radius_side + 2.0` a été appliqué sur le rectangle egui du navigateur dans `sites.rs`. Ce dégagement a permis de libérer la zone de clic initial sur la poignée, mais le panneau revenait toujours à sa taille de départ dès que le glisser débutait vers la droite. En effet, en survolant la zone du navigateur, le curseur entre dans le HWND enfant CEF, et Win32 achemine alors les messages de souris (`WM_MOUSEMOVE`) directement au processus/fenêtre enfant au lieu du parent egui, ce qui interrompt le drag egui.
2. **Second correctif (capture de la souris)** : ajout de `capture_browser_parent_mouse` (`SetCapture(owner)` / `ReleaseCapture()`) dans `flow_browser/windows.rs` et déclenchement dans `app.rs` lors de la détection de la pression sur la poignée. Cela empêche le HWND enfant CEF de capturer les mouvements de la souris pendant le redimensionnement.
3. **Statut d'observation** : cette version a passé `cargo check` et `cargo build`, mais n'a pas pu être testée en direct dans une session de bureau interactive ouverte. Le bon fonctionnement du redimensionnement reste donc **strictement non confirmé**.

**Prévention :** pour CEF Windows, ne pas supposer que `Window::set_bounds` a positionné le HWND après avoir changé sa taille. Toujours comparer le placement client réel et le rectangle cible; convertir les DIP en pixels pour les API Win32 et ne repositionner que l’enfant dont le PID et le parent viennent d’être vérifiés. Pour les splitters et poignées egui jouxtant un HWND enfant Win32, une simple marge statique ne suffit pas si le curseur traverse la zone enfant pendant le glisser : la capture explicite de la souris (`SetCapture`) au niveau de la fenêtre hôte est nécessaire pour maintenir le flux d'événements egui. CEF distingue les DIPs des pixels attendus par Win32 : [coordinate systems](https://github.com/chromiumembedded/cef/blob/master/docs/general_usage.md#coordinate-systems), [SetAsChild](https://github.com/chromiumembedded/cef/blob/master/include/internal/cef_win.h).
