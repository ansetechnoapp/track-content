# Style du panneau Sessions — 14 octobre 2026

Cette proposition cible uniquement le sélecteur et le menu **SESSION** de l’écran **Navigateur**, dans l’état utilisateur où **Travail** est actif et le menu ouvert.

![Proposition de style du panneau Sessions](proposed-session-panel-1273x850.png)

La [spécification](implementation-spec.md) relie chaque contrôle à l’action existante et documente la comparaison code–capture. La capture d’origine est conservée dans [`baseline-user-screen-1273x850.png`](baseline-user-screen-1273x850.png); son build n’est pas identifié. L’image est reconstruisible avec [`render_mockup.py`](render_mockup.py).

L’intention est de supprimer la hauteur vide du menu, rendre la session active et **Renommer** plus faciles à repérer, puis faire remonter **ONGLETS** dans le rail. Les noms visibles **Personnel** et **Travail** sont synthétiques. Aucun autre contrôle ni état n’est ajouté.

Statut : mockup déterministe comparé au code courant et à la capture utilisateur; le style est implémenté dans `src/sites/browser_tab_rail.rs`. `Build-AgentUpdate.mjs --diagnostics` compile le binaire SHA-256 `3f3660c0eff079431fc3fd980df94c3ecf2d1e87c10320ae70e1e3c751b2f613`. `rustfmt --check` et `git diff --check` passent; aucun test n’a été exécuté. La capture utilisateur n’identifie pas son build et les surfaces `--gui-snapshot` existantes ne capturent pas l’écran **Navigateur** avec ce menu ouvert. Le rendu natif post-build de cet état reste donc à confirmer.
