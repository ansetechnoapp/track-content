# Sessions navigateur isolées — 14 octobre 2026

La proposition pré-code ajoute des sessions Chromium nommées et persistantes au rail vertical CEF. La session active reste visible en rail large et compact; chaque page garde son identité de session, même si deux comptes ouvrent la même URL. **Personnel**, **Travail** et **Exemple Service** sont des données synthétiques.

## État des preuves

- Baseline large de la build diagnostique courante, fenêtre native complète et enfant CEF visible : [`initial.png`](../../../work/gui-diagnostics/multi-account-browser-baseline-2026-10-14/initial.png).
- Proposition large avec le menu Sessions : [proposed-wide-session-menu.png](proposed-wide-session-menu.png).
- Proposition large avec le sélecteur fermé et badges visibles sur chaque onglet : [proposed-wide-session-closed.png](proposed-wide-session-closed.png).
- Proposition compacte avec la vue CEF masquée pendant le choix : [proposed-compact-session-state.png](proposed-compact-session-state.png). Cette géométrie est proposée, pas encore capturée dans une build.
- [Spécification précise, propriétaires de modules, migration et plan de validation cookies/localStorage/IndexedDB/restart](implementation-spec.md).
- [Source déterministe des images](render_mockup.py); relancer `python design/native-desktop-mockups/browser-multi-account-sessions-2026-10-14/render_mockup.py` depuis la racine reconstruit les mockups à partir de la baseline listée.

La capture initiale correspond à la build SHA-256 `ccdf0d5516ae7f5b3320c991aac6fd15606311210c303d7ca1a5e7223585d829`, CEF 154.0.34 / Chromium 154.0.8037.98, 1600 × 980. Elle utilise une fixture loopback et un profil temporaire sans compte utilisateur. Le diagnostic complet a échoué après réduction du dock parce que ses pixels CEF sont alors absents; les pixels réduits/stress ne sont donc pas validés. Voir le [`report.json`](../../../work/gui-diagnostics/multi-account-browser-baseline-2026-10-14/report.json).

## Intention UX

Le sélecteur choisit une session; la page active choisit aussi sa session. Le bouton **+** crée une page dans le contexte choisi. Le menu d’une page permet **Ouvrir cette page dans une autre session…** : il ouvre une nouvelle page à la même URL sans déplacer la source. Les profils de stockage ne sont jamais nommés depuis le texte saisi; la session historique réutilise le profil `Default` et les sessions créées reçoivent des identifiants persistants.
