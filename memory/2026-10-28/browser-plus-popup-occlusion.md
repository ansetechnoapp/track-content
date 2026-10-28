# Menu « + » : navigateur temporairement blanc

## Observation et cause

Vidéo utilisateur `20261028-1046-18.5300371.mp4`, 1918 × 1028, 7,34 s, build non identifié. Deux ouvertures du menu **OUTILS LOCAUX** rendent la page blanche; Google revient après fermeture. Le panneau ne se ferme pas. Le bouton global utilise `ui.menu_button`; `sites.rs::sync_browser` traitait toute popup egui, hors sélecteur Espace, comme raison de cacher la vue CEF entière.

## Correction

Le menu publie son rectangle du frame courant. Le shell transmet son intersection avec le viewport en DIP; le runtime applique une région Win32 `viewport moins menu` sur `TrackContent.CefNativeViewport`, sans modifier la région du HWND Chrome. La fermeture restaure la région. Le protocole CEF passe à 7; le protocole bundle reste 5 et les autorités de construction/validation sont alignées.

Le shell capture la souris pendant le menu pour consommer le clic extérieur. L'acquisition est vérifiée, l'ownership est mémorisée, le release attend le mouse-up et son résultat est contrôlé. Le Drop nettoie notre capture seulement sur son thread propriétaire. La revue indépendante a conduit à ces protections contre le relâchement de captures tierces et la capture orpheline lors de la disparition du composant.

## Validation et état

- Runtime CEF Release compilé, puis publié dans l'emplacement canonique `runtime/cef/154.0.34`, protocole 7.
- Quatre tests ciblés `protocol::tests::` réussis, dont découpe hors limites et révisions de présentation. Une première commande de test n'avait pas le chemin CMake; la reprise avec le même environnement CMake/Ninja que le builder a réussi.
- Syntaxe Node, parseur PowerShell, formatage Rust ciblé et whitespace check réussis.
- Premier build Desktop échoué : deux appels à `Component.sync` manquaient les nouveaux arguments et une erreur d'emprunt existait dans la timeline. Ces corrections étaient ensuite présentes dans l'arbre partagé; le build a été relancé.
- Desktop compilé et bundle `97d71c1c0753fd976042afb1ac3979c13eaefbcbdb91973b4e7bf3844112368f` publié/activé dans le raccourci Windows. SHA-256 exécutable `1a1e276014465df2fd1b5f8065a8da163fd1584f9f268b1deb4328cddd13e976`; manifeste runtime `ec6de0c624c4a740780546d22e2de92bd471e233756e9721da0eeef7ec93c03b`. Le build courant émet 54 avertissements; ils ne constituent pas une validation de qualité globale.
- Premier smoke `work/browser-plus-occlusion-20261028-v1` : 23/24 contrôles réussis, arrêt avant le scénario « + » sur timeout de bascule manuel → piloté. Le nettoyage a arrêté seulement les processus du fixture. Ce run ne valide donc pas le correctif du menu, et l'échec est conservé.
- Le scénario ciblé `--primary-selector-only` est désormais exécuté directement en mode manuel, sans dépendre de la bascule CDP ou des tests médias. Une sonde JavaScript servie par le fixture confirme son initialisation par HTTP et signale chaque clic de page au serveur local; les clics de fermeture doivent rester à zéro. Le scénario conserve les preuves de pixels et les véritables entrées souris/clavier Windows.
- La reprise v2 a rencontré le timeout de préparation FFmpeg avant toute GUI. Cette préparation de médias est retirée du seul mode ciblé (la suite complète la conserve). Reprise `work/browser-plus-occlusion-20261028-v3`, qualification en cours; aucun verdict média n'est revendiqué pour ce scénario.
- V3 a échoué sur fermeture pendant startup avant CEF, V4 sur expiration du heartbeat, V5 sur admission mémoire et V6 sur le démarrage du hook WinEvent. Le scénario ciblé ouvre désormais directement le navigateur manuel; il n'exécute ni bascule de mode ni fermeture pendant startup, tolère le rejet explicite de navigation idempotente sur heartbeat expiré et attend jusqu'à 60 s le hook de diagnostic. Les clics ne sont jamais rejoués.
- V7 a atteint le menu : captures natives `local-tools-open-0-native-screen-1.png` et `local-tools-closed-0-native-screen-1.png` prouvent la page visible autour du menu puis après sa fermeture. 46/47 contrôles passent; seul le clic extérieur reçu par la page échoue (compteur HTTP=1). Le helper réactivait la fenêtre via `AttachThreadInput` même si elle était déjà foreground, pouvant perturber la capture. Il retourne désormais immédiatement dans ce cas. V8 reteste le même binaire pour départager le helper et le code de capture; validation en cours.
- Pour les essais graphiques v6 et suivants, la réserve est ajustée localement à 7 168 Mio, avec estimation 1 536 Mio et les verrous GUI/CEF conservés. Les scénarios qui n'ont pas été admis ou ont échoué restent sur disque.
- La réservation de compilation reste 3 072 Mio / un thread avec verrou Cargo; pour ce seul build, la réserve système a été ajustée localement de 8 192 à 7 680 Mio. Aucun autre processus n'a été arrêté pour libérer la mémoire. Le builder en attente appartenant à cette intervention a été arrêté avant sa relance configurée, après vérification de son identité et de l'absence d'enfant.

Les consignes et diagnostics propriétaires sont liés depuis `memory/agents/07-logiciel-de-bureau.md`; l'inventaire UI et le contrat live décrivent le comportement courant. Les changements préexistants du dépôt sont conservés.

## Qualification finale du menu

[V8](../../work/browser-plus-occlusion-20261028-v8/report.json) : **44/44 contrôles du menu réussis**, quatre cycles réels à 1280 × 820 points / PPP 1, dans le dock. Huit captures écran confirment la page autour du menu puis sa région entière après fermeture; le dernier couple ouvert/fermé a été examiné directement. Les deux clics extérieurs sont consommés (compteur HTTP zéro), et les deux fermetures Échap réussissent. L'occlusion mesurée vaut `(117, 0, 226, 225)` DIP à l'ouverture et `null` après fermeture. Le même binaire est utilisé entre V7 et V8; seule la réactivation superflue de la fenêtre par le helper a été retirée.

Le rapport global reste **79/81**, car la fermeture WM_CLOSE du fixture échoue et son nettoyage doit arrêter le descendant vérifié PID 1980. Aucun processus utilisateur étranger n'a été arrêté. Ces deux contrôles concernent la fermeture générale, pas les 44 contrôles du « + »; le cycle de vie complet n'est pas déclaré validé. La revue des traces antérieures trouve la région/menu inactifs lors du blocage de fermeture, et V3 échoue même avant CEF. Aucun verdict média ni autre DPI n'est revendiqué.

Le correctif du masquage du « + » est compilé, activé et qualifié dans ce périmètre; la fermeture générale reste un incident distinct observé à traiter séparément.

Contrôle final de la session habituelle : `desktop status` trouve le PID 43632, session `cfb40099-9ce8-49bd-8d88-d9be48e21645`, dans Studio de montage avec le dock Navigateur visible. `Win32_Process.ExecutablePath` correspond exactement au bundle `97d71c1c…`; le runtime de cette même copie annonce protocole 7, identité vérifiée, page attachée et viewport visible. La version corrigée est donc déjà chargée dans la fenêtre ouverte. Ce constat porte sur identité/état live, pas sur une nouvelle capture des pixels du profil utilisateur; aucune action de projet ni navigation de page n'a été exécutée pour ce contrôle.
