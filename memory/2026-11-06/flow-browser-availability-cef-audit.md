# Audit du navigateur intégré et de Google Flow — 6 novembre 2026

## Faits observés

- La capture reçue montre `flow.google.com/unavailable` et le message de Google indiquant que Flow n’est pas accessible. Elle décrit l’état de la capture, pas celui du profil live au moment de l’audit.
- Le bundle local `d6ede98a76f2f240ba6f13af5037cadf2232cfaec2e7291f0886448c3caab586`, construit le 6 novembre, a démarré avec une identité runtime validée : CEF `154.0.34`, Chromium `154.0.8037.98`, protocole CEF 9. Dans le profil **Personnel**, `flow-inspect` a lu `https://flow.google.com/` à l’accueil (`status: home`); le texte d’indisponibilité n’a pas été retrouvé. Aucun projet n’a été créé et aucune génération n’a été lancée.
- `flow_browser/native_downloads.rs::surface_policy` fixe `navigation_origins: None`; `browser-runtime/src/host.rs::navigation_allowed` autorise alors les URL HTTP(S), et le test `unrestricted_manual_browser_policy_keeps_safe_chrome_pages_and_http_navigation` couvre explicitement `https://flow.google.com/`. La recherche du code navigateur n’a trouvé aucun remplacement du User-Agent.
- L’[index officiel des builds CEF](https://cef-builds.spotifycdn.com/index.json) liste pour Windows x64 le build stable CEF `156.0.15+gcf671c0+chromium-156.0.8078.80`, daté du 31 octobre. La fiche du [crate Rust cef](https://crates.io/crates/cef) liste `156.3.0+156.0.15`, publiée le 1er novembre. Le runtime du dépôt, CEF 154, est donc derrière le build upstream publié.

## Décision et limite de mise à jour

Le code ne bloque pas Flow et le message `/unavailable` n’a pas été reproduit dans le profil live; son explication précise côté compte ou disponibilité n’est pas confirmée.

Aucune DLL CEF n’a été remplacée. Le runtime distribué est construit avec `proprietary_codecs=true` et `ffmpeg_branding="Chrome"`; le seul SDK de codecs conservé ici est CEF 154. Aucun SDK CEF 156 équivalent ni arbre de compilation Chromium 156 n’est disponible. Substituer l’archive CEF publique 156 sans ces options ferait perdre la garantie H.264/AAC du navigateur partagé. Une mise à jour sûre exige un build CEF 156 avec codecs, puis l’alignement des bindings `cef`, du runtime, du packaging et de leurs validations.

Le navigateur a été remis en mode manuel. L’onglet de contrôle est revenu sur Google et l’onglet Flow est resté à l’accueil. Aucun code applicatif n’a été modifié; la suite Rust du helper n’a pas été exécutée.
