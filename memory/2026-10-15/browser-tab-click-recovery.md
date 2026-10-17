# Reprise des onglets après interruption du navigateur

## Faits observés

La vidéo utilisateur `20261015-1047-22.6832654.mp4` montre le Navigateur plein écran, quatre onglets dans le profil « Recherche B-roll », le placeholder « Ouverture de la page d’accueil… » et, après clic, « Ouvre d’abord le navigateur intégré. ». La première capture egui live reproduit ce bandeau. Une capture egui exclut cependant les pixels du HWND Chromium : elle ne prouve pas à elle seule l’absence du moteur. Pendant l’analyse, les deux autres chats actifs utilisent et changent aussi cette fenêtre; l’utilisateur a explicitement autorisé leur coordination.

## Cause vérifiée dans le code

`activate_page` exigeait `self.session`, alors que les pages pouvaient rester en cache après une fermeture supervisée. Les clics arrivaient au gestionnaire mais ne pouvaient relancer aucune page. L’initialisation à l’entrée refusait aussi de démarrer si cette liste était non vide. Le retry manuel dépendait uniquement du retry initial; une erreur après démarrage pouvait en outre être remplacée par le statut de fermeture et perdre son état de reprise.

Le défaut de contexte CEF antérieur est documenté séparément dans [cef-session-context-resolution.md](cef-session-context-resolution.md). L’annulation du démarrage provoquée par le masquage d’un popup est corrigée dans le lot commun par `flow_browser/lifecycle.rs`, qui distingue `workspace_active` de `viewport_visible`; ne pas confondre cette cause avec l’échec du gestionnaire d’activation.

## Correction

- `sites/flow_browser/page_recovery.rs` convertit les onglets affichés en URLs et profils validés pour relancer le moteur, en sélectionnant la page cliquée. Les anciens IDs CEF ne sont pas envoyés à la nouvelle instance.
- `activate_page`, `new_page` et la navigation après interruption réutilisent cette reprise; « + » garde le profil courant et les pages existantes. Un profil absent est refusé, sans substitution par Personnel.
- Une sortie du moteur conserve la liste comme intention de reprise. L’erreur primaire reste disponible après fermeture confirmée et Réessayer peut être proposé après une panne d’une session établie.
- `sites.rs` retire l’erreur d’activation après une demande réussie et ne bloque pas l’adresse sur un identifiant CEF périmé lors d’une réouverture.

La présentation reste celle de l’interface existante; aucune refonte graphique n’est demandée. Le correctif de cycle de vie est séparé du travail CAPTCHA en cours dans `human_verification.rs`.

## Validation

`rustfmt --check` ciblé et `git diff --check` ciblé passent. Première compilation interrompue par une erreur syntaxique transitoire du fichier `human_verification.rs` écrit en parallèle; ce fichier a ensuite été corrigé par son chat propriétaire. Un builder intermédiaire a été annulé pendant la centralisation; son bail venait d’être acquis, et ses enfants ont confirmé leur sortie avant la compilation commune.

Le chat coordinateur « Lister les sites de B-roll (5) » rapporte **30/30 tests `sites::flow_browser` et 8/8 tests JavaScript B-roll réussis**, dont deux tests de reprise (sélection d’une URL dans son profil et ajout d’une page sans perte des précédentes), masquage popup vs activité du workspace et vérification humaine. Aucune suite de tests lancée directement dans ce chat.

Le build final `Build-AgentUpdate.mjs --diagnostics --activate` est publié sous SHA-256 `b13d9775eceb1a56364d4a91d51f5d78481765bb715f6e05747ebf4bb7d8d2c7`, 66 335 232 octets, reçu `target/agent-updates/latest.json` horodaté `2026-10-15T11:10:34.335Z`. Le runtime CEF a ensuite été reconstruit à partir du source courant; `track-content-browser.dll` a le SHA-256 `60cdfae6c6d6eb8682e6a0f5139adf1253749b1d00e0661593d8bec80cf9222c`, consigné dans `runtime/cef/154.0.34/runtime.json`. Lors du premier démarrage, `BeginRestore` a échoué une fois, puis l’unique reprise automatique a réussi et a restauré les pages.

La vérification live du 15 octobre a réussi sur la fenêtre existante, sans modifier les données du profil ni fermer la fenêtre native. Le rail a sélectionné A (page CEF 6) puis B (page 7) avec les clics natifs. Le bouton `+` a créé une page 8 dans le profil `Recherche B-roll` sans changer le PID CEF; la navigation a créé une seconde fixture, page 9. Le nettoyage a fermé uniquement ces pages de test et a rendu le navigateur au mode manuel. État final `agent-control status`: `controlled=false`, `process_alive=true`, `ipc_connected=true`, `page_view_attached=true`, `viewport_visible=true`, `workspace_active=true`, aucun `error`/`closing_error`, actions d’onglet déverrouillées, et les cinq pages d’origine 1–5 toujours dans leur profil. CEF a repris avec le PID 34732 après la transition de mode. Les preuves structurées du probe sont dans `work/browser-tabs-recovery/2026-10-15/live-click-*.json`, `live-plus-*.json` et `live-cleanup-*.json`.

## Prévention

Une liste d’onglets en cache ne prouve pas la présence d’une session Chromium. Après reprise, les URLs et profils conservent l’intention utilisateur, et les IDs des pages proviennent exclusivement de la nouvelle instance. Distinguer la visibilité des pixels de l’activité du cycle de démarrage; conserver l’erreur primaire jusqu’à une reprise effective.

## Vérification après reconstruction — 15 octobre 2026

Le runtime CEF (`track-content-browser.dll` SHA-256 `f24da5221f153a8c3cfaf266c7afaeef465d5809fc3cd4972c87987bf059547f`) et le shell activé (`e58d712d943bc17aa2ad666dc1fbc8030486007920ef1b25082d6f11c1fddffb`) ont été reconstruits. Le démarrage a restauré sept pages, avec Pexels actif et sans verrouillage. Cinq onglets Favoris ont ensuite disparu : les événements 952–958, de 16:28:32.906 à 16:28:39.987 UTC, montrent les pages se réduire de sept à deux tandis que l’ID actif avance de 1 à 7. À chaque événement, le runtime est déjà `running`, `controlled=true`, `pending_open=false`, `pending_startup_pages=0` et le PID CEF reste 27844; cela ne correspond donc pas à une fermeture de `switch_mode` encore en cours. Aucun événement `command.completed` de fermeture n’apparaît dans cette fenêtre. Le clic de test n’a été envoyé qu’à 16:28:48.761 UTC; il est postérieur à la disparition. L’origine des fermetures reste inconnue et aucune attribution ne doit être faite à ce clic ou à la transition de mode.

Une validation native ultérieure confirme le correctif sur les deux onglets restants : clic sur « Favoris » → `active_page_id=6`, puis sur Pexels → `active_page_id=7`. `targets chrome_sites` confirme que les deux pages CDP restent présentes. Le runtime demeure `running`, sans erreur, sans pages en attente, avec les actions déverrouillées; Pexels est actif. Les cinq onglets disparus ne sont pas recréés tant que leur fermeture d’origine n’est pas expliquée ou que l’utilisateur ne demande pas leur restauration.
