# Actions de l’onglet dans le Navigateur — 15 octobre 2026

Le cadre rouge de la capture utilisateur isole les commandes de la page active. L’icône `…` sert à ouvrir la page dans une autre session; `×` ferme cette page. Les infobulles existent déjà, mais le fond clair des boutons et leurs glyphes blancs les rendent peu visibles sur l’onglet aubergine.

La proposition conserve le comportement et la ligne compacte approuvée en V4. Elle agrandit les deux cibles à 25 px, donne à chaque bouton un fond contrasté et garde les infobulles explicites.

![Proposition avec les commandes de l’onglet mieux visibles](proposition-actions-onglet.png)

Voir la [spécification](implementation-spec.md), la [comparaison agrandie](comparaison-detail-actions.png), la [capture propre](baseline-user-screen.png) et la [capture annotée](baseline-user-annotated.png).

## Revue de la version compilée

La capture egui [post-build à 1280 × 820](postbuild-egui-browser-1280x820.png) montre la page **Google** sélectionnée et confirme la taille, l’écart et le contraste des deux commandes. L’[agrandissement des boutons](postbuild-actions-detail.png) permet d’examiner les glyphes. Le build diagnostic porte le SHA-256 `026bf2b128e364eb6ffd222439033379af8ac7ea3af586462b9e1aeeda8877dd`.

La capture vient du vrai écran `Screen::Browser` dans un profil temporaire isolé. Le framebuffer egui n’intègre pas les pixels CEF; la page Web n’est pas incluse. Le build passe, les contrôles de formatage et d’espaces passent, et aucun test automatisé n’a été lancé.
