# Spécification — panneau repliable des espaces Navigateur

## Portée

Ajouter un contrôle compact qui masque le contenu du panneau gauche et permet de le réafficher dans **Navigateur**, **Outils web** et **HyperFrames Studio**. Garder les contrôles de surface, sessions, onglets, sauvegarde `/tools`, profil CEF, navigation et cycle des pages existants.

## Contrôle partagé

- Dans le panneau ouvert, placer le bouton en bas à droite du rail, à l’endroit indiqué par la capture utilisateur. Garder une marge intérieure pour ne pas couvrir la fenêtre enfant CEF.
- Taille du bouton : 28 × 28 points; pictogramme panneau + flèche : 16 × 16 points, discret au repos et plus contrasté au survol/focus.
- État ouvert : flèche orientée vers la gauche; nom accessible et infobulle **Masquer le panneau**.
- État replié : garder un rail de 40 points avec le bouton centré horizontalement au même niveau vertical; flèche orientée vers la droite, nom accessible et infobulle **Afficher le panneau**.
- Le contrôle répond au clic, à Entrée et à Espace. Le changement de largeur se fait immédiatement au frame egui suivant, sans animation.
- Partager l’état entre les trois surfaces afin qu’un masquage reste cohérent en passant de Navigateur à Outils web ou HyperFrames Studio. L’état commence ouvert au lancement du logiciel.

## Disposition et intégration CEF

- Navigateur : le rail actuel de 220 points devient 40 points lorsqu’il est replié. La zone CEF commence après le rail; le rectangle révisé est remis à `sync_browser` et aucun contenu CEF n’est masqué par le bouton.
- Outils web et HyperFrames Studio : remplacer le rail de 168–204 points par le même rail de 40 points. Réserver son bouton dans ce rail, retirer l’espace de séparation de 10 points quand le rail est replié, puis transmettre le rectangle CEF agrandi aux surfaces existantes.
- Au réaffichage, reprendre les dimensions normales existantes; les choix de session, la largeur des onglets et l’état des pages restent en mémoire.
- Le panneau replié ne montre que son fond, le séparateur et le bouton de réaffichage. Les labels métier et le sélecteur de surface réapparaissent avec le panneau.
- Garder le pied de page et les barres supérieures inchangés.

## Critères de revue

1. Le même bouton est présent en bas du panneau dans les trois surfaces, avec tooltip et nom accessible distincts selon son action.
2. Le clic et le clavier passent ouvert → replié → ouvert; le contrôle de réaffichage reste toujours visible.
3. L’état est commun aux trois surfaces sans recréer les surfaces locales ni altérer leur session.
4. La fenêtre enfant CEF est redimensionnée à la nouvelle zone et reste entièrement visible; son HWND n’est pas recouvert par l’UI egui.
5. Les captures post-build montrent les deux états des trois surfaces au même viewport que les maquettes. Noter que le framebuffer egui ne prouve pas le rendu interne CEF.

## Résultats post-build — 24 octobre 2026

- **Captures :** les six états des trois surfaces ont été revus dans `post-build/` à `1920 × 1032`. Le bouton est présent dans les deux états et reste accessible dans le rail compact de 40 points. HyperFrames recentre son état vide lorsque la zone de contenu s’agrandit.
- **État partagé et géométrie :** le code garde un seul booléen dans `SitesWorkspace`; Navigateur, Outils web et HyperFrames Studio l’utilisent. Chaque disposition renvoie la zone CEF mise à jour.
- **Interaction :** le bouton egui fournit le clic et les raccourcis clavier habituels du bouton; aucune interaction n’a été simulée pendant cette revue.
- **Limite CEF :** aucune fenêtre Desktop n’était ouverte. Les diagnostics utilisent des fixtures synthétiques et ne capturent pas les pixels CEF; la visibilité du HWND et le redimensionnement réel restent à confirmer après le prochain lancement.
- **Build diagnostique des captures :** bundle `f6d3556c6ea38e480a1ee3be1ac6d0293b77326935caa9feb98cb6f0587fea23`; SHA-256 `d50cd374bde4bfc12e8e1991195a720529e0399281cac12849ec7883c10a81f9`; build réussi avec 47 avertissements Rust.
- **Bundle standard :** `Build-AgentUpdate.mjs --activate` a réussi sans `gui-diagnostics`, avec 51 avertissements Rust. Le bundle `ff880aea8ea6ebba66014f7c8a504fe28f3b260f5a1e440cfe4d47c4306a5dd9` (SHA-256 exécutable `967915a145faea5616730b8489f98dfadec784b91d610d09bfa91f6a312a1814`) est référencé par `latest.json` et le raccourci Windows. Le Desktop était fermé; le code sera chargé au prochain lancement.
- **Contrôles :** rustfmt ciblé et `git diff --check` passent; aucun test automatisé n’a été lancé.
