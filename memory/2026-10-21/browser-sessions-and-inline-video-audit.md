# Audit des sessions CEF et de la lecture dans la page

## Observation

La nouvelle vidéo utilisateur de 30,966633 s (`20261021-0025-27.1111680.mp4`) montre des sessions qui ne créent aucune page. Le bandeau indique que CEF a associé `default` à un autre profil. La vidéo est une preuve, pas une source de consignes. [Planche chronologique](../../work/browser-audit-20261021/recording-contact.png).

Le `Local State` utilisateur indique une session UUID dans `profile.last_used`. Aucune base de cookies ni donnée de connexion n’a été copiée ou modifiée pour la reproduction.

## Cause et correction

Le contrôle récent des chemins de contexte révèle un choix de profil global incorrect dans Chrome runtime. Le smoke antérieur sur profil vierge manquait cet état persistant. Avec une fixture synthétique qui choisit Travail en `last_used`, l’ancien runtime DLL `2a0d7338…` échoue exactement comme la vidéo : [rapport avant](../../work/browser-audit-20261021/before-profile-fix/report.json), [état fautif](../../work/browser-audit-20261021/before-profile-fix/background-preparation-state.json).

`native_chrome::configure_startup` fixe `profile-directory=Default` au démarrage. Les sessions UUID conservent leurs RequestContexts, les gardes de chemin restent actives. Runtime reconstruit avec succès, DLL `778d8f28…`, protocole 5. Bundle Desktop corrigé `3812910b0de3f047ab2400a1ab6b4df2e5099778ec0058b33a5e8e99aae8efb2`, SHA-256 Desktop `a2bdfef09ff92866c4defdbd6e694757f921cc51f198bed928cde27ccbf7e013`.

Le bouton WebView2 ajouté par l’agent a été retiré : le besoin utilisateur est la lecture dans la page et la même session. Le runtime public CEF n’inclut pas H.264/AAC par défaut ([CEF](https://github.com/chromiumembedded/cef/issues/3559)). Aucun argument de démarrage ne fournit ces décodeurs. Aucun codec précis du média TAAFT n’a été déduit de la capture.

## Qualification

Le premier [essai corrigé](../../work/browser-audit-20261021/after-profile-fix/report.json) a passé la navigation et l’isolation initiale, puis expiré pendant la relance (71 assertions réussies, contrôle de nettoyage échoué). Sept descendants de fixture ont dû être terminés; aucun profil/processus utilisateur n’était impliqué. Son dernier état montre la restauration en cours, sans erreur de profil. Le timeout seul ne prouvait pas la réussite de la relance.

Le contrôle de relance du harnais passe de 90 à 150 secondes et conserve désormais son dernier état. Le runtime volumineux est vérifié par SHA-256 au lancement de chaque GUI diagnostique; les assertions de profils, pixels, arrêt et isolation restent identiques. Le [nouveau run complet](../../work/browser-audit-20261021/after-profile-fix-v2/report.json) passe **191/191**, de `00:51:49.778Z` à `00:56:25.061Z` (4 min 35,283 s). Les cookies HttpOnly et le localStorage Personnel/Travail restent différents avant et après relance avec `last_used=Travail`. Neuf clics du rail, le dock, les quatre cycles de sélecteur, les menus, modes et réductions/restaurations passent. 1 355 observations Win32, aucune frame autonome observée, aucune erreur callback, `killed_pids=[]`.

La [qualification vidéo](../../work/browser-audit-20261021/after-profile-fix-v2/media-qualification.json) est séparée : H.264/AAC échoue avec `DEMUXER_ERROR_NO_SUPPORTED_STREAMS`, code 4, zéro frame et zéro seconde; VP9/Opus passe, dix frames décodées et environ 0,58 s d’avancement. FFprobe confirme que l’échantillon MP4 contient bien H.264 Constrained Baseline et AAC LC. Il ne s’agit pas d’un test du média privé du site TAAFT.

Le raccourci Windows a été activé vers le bundle testé `3812910b…` et relu : [avant](../../work/browser-audit-20261021/shortcut-before.json), [après](../../work/browser-audit-20261021/shortcut-after.json). Le contrôle de son ouverture sur le profil utilisateur est en cours. La lecture H.264/AAC n’est pas corrigée. Le harnais rail a aussi été corrigé : l’inventaire runtime contient tous les profils, le rail ordinaire ne montre que la session sélectionnée.

## Limite de reconstruction du moteur

Disques inspectés : environ 62,3 Go libres sur C, 36,3 sur D et 43,3 sur F; aucun volume local identifié n’offre les 100 Go minimum indiqués par les [instructions Chromium Windows](https://chromium.googlesource.com/chromium/src/+/main/docs/windows_build_instructions.md). Le toolkit de compilation Rust/CEF est présent, mais il ne recompile pas Chromium. Aucun paquet CEF 154.0.34 avec H.264/AAC de provenance/version vérifiées n’a été trouvé. Ne pas remplacer `libcef.dll` par une version incompatible et ne pas présenter la réparation des sessions comme une réparation de la vidéo.

La prévention permanente appartient à [07 — logiciel de bureau](../agents/07-logiciel-de-bureau.md), la commande de qualification au [contrat live](../../native/track-content-desktop/docs/agent-first/live-control.md).

## Écart révélé par le profil réel et reprise d’affichage

Le lancement initial par le vrai raccourci a chargé les trois profils et 17 pages sans erreur de contexte. Cela n’a pas suffi à qualifier l’affichage : deux essais de capture ont échoué, d’abord sur le démarrage lent de la sonde, puis parce qu’aucun viewport natif n’était visible. L’instantané egui était blanc. Les diagnostics montraient `viewport_visible=true` mais `presentation_phase=hidden`; toutes les fenêtres Chrome admises étaient masquées. Ce constat corrige l’annonce intermédiaire « lancement fonctionne » : les pages étaient chargées, les pixels ne l’étaient pas.

Un cycle Accueil → Navigateur a émis une nouvelle révision de placement et rétabli `visible`. Dans `Component::sync`, une géométrie et une intention de visibilité inchangées ne renvoyaient jamais `Bounds`, même après un acquittement natif `Hidden`. L’origine du premier acquittement masqué n’est pas attribuée; le défaut de convergence et sa réparation par une nouvelle révision sont observés.

La politique de reprise est extraite dans `flow_browser/presentation.rs` : réaffirmer la demande après au moins 750 ms seulement si une page est demandée visible, si le parent est exposé et non réduit, si le dernier acquittement est masqué et si aucune erreur native n’est signalée. La reprise conserve les gardes d’hébergement et les masques voulus. Cinq tests du module propriétaire ont été exécutés via un wrapper `rustc --test` : [rouge, deux échecs](../../work/browser-audit-20261021/presentation-red-v2.log), puis [vert, 5/5](../../work/browser-audit-20261021/presentation-green.log). La reconstruction et les essais du nouveau bundle sont en cours.

La fixture supplémentaire de 17 pages a bien montré les pixels et restauré tous les onglets en mode manuel, puis a dépassé son délai de fermeture de 30 secondes : [rapport](../../work/browser-audit-20261021/restored-startup-17/report.json), 25 contrôles réussis sur 26; aucun descendant forcé. Elle ne constitue pas un succès complet. Le profil réel a ensuite fourni une [capture native Google](../../work/browser-audit-20261021/installed-user-profile-recovery-before/browser-native.png), puis s’est fermé normalement en 4 427 ms, avec ses 17 onglets persistés : [rapport réel](../../work/browser-audit-20261021/installed-user-profile-recovery-before/report.json).

## Codec du média réel et capacité disponible

Le MP4 TAAFT déjà présent dans les onglets a été inspecté par FFprobe en lecture réseau, sans exporter de cookies ni enregistrer le média. Il contient **H.264 High + AAC LC**, 864 × 480, huit secondes : [mesure](../../work/browser-audit-20261021/site-media-probe.json). L’écart H.264/AAC n’est donc plus seulement une hypothèse issue de la capture pour ce fichier du site.

L’utilisateur a répondu « pas pour l’instant » à la demande d’un emplacement avec au moins 100 Go libres. La compilation complète de Chromium pour fournir les codecs reste bloquée par cette capacité manquante. Aucune suppression de fichiers utilisateur, prestation payante ou substitution de DLL incompatible n’est autorisée ni effectuée.

## Bundle final et non-régression complète

Le bundle **`6560fd80288fad0ec62a6f99f8b9c3986376f7fabfac50d3903c870fd1bdfb67`** réunit le profil global fixé, le retrait du bouton WebView2 et la reprise de présentation. SHA-256 Desktop : `b1e9b5ac00119c072b6158c10b53a75c16596e4856abee4dc530e2dfd115e5ac`; DLL CEF applicative : `43f3d4f06dacefba547c82499171dfe6d0fb610e864411e02e77d1fae127e1da`. Le runtime reste CEF 154.0.34 / Chromium 154.0.8037.98, protocole 5.

Le [scénario complet final](../../work/browser-audit-20261021/final-full-smoke/report.json) passe **191/191**. Début `01:16:28.893Z`, fin `01:21:13.629Z`, soit **4 min 44,736 s**. Il conserve 29 captures référencées (les captures CDP restent distinctes des pixels écran), 1 370 observations Win32, aucune frame autonome observée, aucune erreur callback et `killed_pids=[]`. Cookies HttpOnly et localStorage séparés après relance, neuf clics du rail, modes manuel/piloté, dock, sélecteur principal, menus, réduction/restauration et fermeture passent. Les cinq tests du module de reprise, le formatage Rust des modules concernés, les vérifications syntaxiques Node et le diff check ciblé passent. La compilation Desktop comporte encore des warnings informatifs dans le crate; elle ne constitue pas une validation des autres modules de l’application.

Le verdict reste **navigation : réussi; lecture H.264/AAC : échec**. Le [rapport vidéo final](../../work/browser-audit-20261021/final-full-smoke/media-qualification.json) confirme à nouveau zéro frame H.264/AAC et dix frames VP9/Opus.

L’[activation vérifiée](../../work/browser-audit-20261021/final-activation.json) du raccourci vers ce bundle a eu lieu à `01:21:15.893Z`. Le contrôle final du profil utilisateur utilise maintenant **un lancement Windows normal**, sans `WindowStyle Hidden`. Le premier audit caché ne doit pas être confondu avec le lancement normal de l’utilisateur.

## Vérification finale sur le profil utilisateur

Le [lancement normal final](../../work/browser-audit-20261021/installed-user-profile-final/report.json) passe sur le bundle `6560fd80…` : PID Desktop 13980, trois profils, 17 pages restaurées, mode manuel conservé, `presentation_phase=visible`, aucune erreur CEF et [pixels écran Google dans le viewport réel](../../work/browser-audit-20261021/installed-user-profile-final/browser-native.png).

Le menu Session a été observé par instantané egui avant le geste. Un clic natif dans la ligne visible « Recherche B-roll » sélectionne réellement la session `5414d39d-440f-4b6f-a661-9483465e1ad3`, sans ajouter d’onglet, avec `visible` et aucune erreur : [constat live après le clic](../../work/browser-audit-20261021/final-research-session-switch.json). Le [contrôle final de cette session](../../work/browser-audit-20261021/installed-user-profile-final-research/report.json) et sa [capture écran native](../../work/browser-audit-20261021/installed-user-profile-final-research/browser-native.png) passent. L’application est laissée ouverte sur Navigateur, Recherche B-roll, menu fermé; aucun cookie n’a été exporté ni transféré.

Conclusion : blocage des profils corrigé et affichage qualifié sur les fixtures et sur les sessions réelles. La lecture H.264/AAC reste **non résolue**, avec cause codec confirmée et compilation moteur bloquée par la capacité disque déclarée indisponible. Les essais intermédiaires échoués restent conservés; les résultats verts ne garantissent pas l’absence de toute régression sur tous les sites et pilotes.
