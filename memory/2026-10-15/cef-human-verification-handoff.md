# Vérification humaine dans le navigateur CEF

Date : 2026-10-15

## Faits observés

- La capture utilisateur montre Pexels sur la page Cloudflare « Vérification de sécurité en cours », dans le profil CEF « Recherche B-roll ». L’utilisateur confirme que la vérification revient immédiatement en boucle après son clic.
- Le code configure déjà un profil persistant et `persist_session_cookies: 1`, pour le contexte global et les sessions isolées. Les préférences consultées ne désactivent ni JavaScript ni les cookies. Aucun transfert de cookies du navigateur personnel n’a été effectué.
- L’outil officiel `https://debug.challenges.cloudflare.com/`, ouvert uniquement dans le navigateur CEF intégré, affiche en mode piloté « Automated Browser Detected » avec `navigator.webdriver=true`. La page confirme `cookieEnabled=true` et un user-agent Chromium standard.
- Après fermeture normale et réouverture du même profil en mode manuel, sans endpoint CDP et sans `--remote-debugging-port` dans les renderers, les pixels de l’outil officiel affichent « Succès ! », « ALL CLEAR » et « Diagnostics passed ». Capture locale : `.tmp/captcha-diagnostic/cloudflare-manual.png`.
- D’autres chats travaillaient simultanément sur les onglets et la visibilité du même navigateur. L’utilisateur a explicitement autorisé leur coordination dans « Corriger les clics sur les onglets ». La relance commune est confiée à « Lister les sites de B-roll (5) ».

## Cause confirmée et limites

Le mode piloté utilise CDP sur un port dynamique (`--remote-debugging-port=0`) et Cloudflare le classe comme automatisé. Le diagnostic officiel réussit après passage effectif au mode manuel. Cela établit un problème de mode pour la vérification humaine; cela ne prouve pas que toutes les décisions propres à Pexels auront le même résultat.

Une seconde erreur du code a été identifiée : `switch_mode` accusait réception d’une demande reçue pendant `closing_started` sans appliquer le mode demandé. Un passage manuel pouvait donc être ignoré pendant une transition.

## Correction

- Nouveau module `flow_browser/human_verification.rs` : détection passive des titres Cloudflare français/anglais connus et des URL de challenge, en utilisant les métadonnées natives. Le même mécanisme conserve la suspension existante des connexions Google.
- Passage au mode manuel dans le même profil, arrêt du contrôleur et de la reprise automatique du sélecteur, fermeture normale puis restauration des pages. Aucune interaction automatisée avec le CAPTCHA, aucune modification de `navigator.webdriver`, du user-agent ou de la sandbox.
- Pendant une fermeture déjà engagée, le dernier mode demandé est appliqué au prochain processus; le plan de restauration est conservé.
- Le helper CDP retourne `BROWSER_MANUAL_HANDOFF` en mode manuel, au lieu de suggérer immédiatement sa réactivation. La navigation B-roll retourne `human_verification_required` si ce passage intervient pendant son observation.
- Contrat et limites documentés dans `docs/sites-integration.md` et `docs/agent-first/live-control.md`. Les CAPTCHA intégrés à une page dont le titre est ordinaire exigent encore une demande explicite de mode manuel.

## Validation

- `cargo test --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop human_verification -- --test-threads=1`, sous bail partagé : **3 réussis, 0 échec**, 381 filtrés.
- Tests : pages de sécurité reconnues; contenu normal/pages internes exclus; demande manuelle pendant fermeture appliquée avec restauration conservée.
- Intégration coordonnée : les **30 tests `sites::flow_browser` réussissent**, dont les trois ci-dessus et les nouveaux cas de cycle de vie/reprise des onglets. Reçu vérifié : `work/browser-tabs-recovery/2026-10-15/rust-tests.json` (`code: 0`, 30 réussis, 358 filtrés).
- `node --check` sur `agent-control/cdp.mjs` et `agent-control/broll-commands.mjs` : succès.
- `targets chrome_sites` en mode manuel renvoie effectivement `BROWSER_MANUAL_HANDOFF`.
- Le test de régression CEF en direct confirme les clics natifs de sélection A puis B; « + » crée une page dans le profil B-roll; le menu du rail n’interrompt pas le moteur. Les pages locales de test et la page créée par « + » ont été fermées, puis le navigateur est revenu au mode manuel.
- Avec le runtime CEF aligné au source (SHA-256 de `track-content-browser.dll`: `60cdfae6c6d6eb8682e6a0f5139adf1253749b1d00e0661593d8bec80cf9222c`), la fixture locale de titre `Un instant…` déclenche réellement le handoff : mode manuel, endpoint CDP nul, même profil et pages conservées. Le runtime reste attaché et vivant.
- En mode piloté, Pexels a émis le titre `Un instant…`; le changement vers le mode manuel a été observé dans le profil Recherche B-roll. Le titre complet de Pexels a ensuite été observé, mais l’utilisateur n’a pas encore confirmé que le CAPTCHA est résolu et que l’accès reste durable. Ne pas annoncer de succès Pexels avant cette confirmation.
- Le build Desktop `b13d9775eceb1a56364d4a91d51f5d78481765bb715f6e05747ebf4bb7d8d2c7` est activé; le composant CEF séparé a également été reconstruit et sa DLL correspond à son manifeste `runtime.json`.

## Prévention

Le contrat de reprise et les limites de compatibilité appartiennent à `docs/sites-integration.md`; ne pas confondre un navigateur contrôlable par agent avec un contexte approprié à une vérification humaine.
