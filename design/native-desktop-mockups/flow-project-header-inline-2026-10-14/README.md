# Contexte Flow dans le bandeau du navigateur — 14 octobre 2026

**Statut :** maquette pré-code pour la demande de déplacer le contenu encadré en vert dans le bandeau encadré en rouge. La référence est la capture utilisateur `codex-clipboard-d0bd6284-bf58-4adf-a8e9-006938cd93de.png`; son identité de build n’est pas vérifiée. `agent-control.mjs status` ne détecte aucune fenêtre ouverte pendant cette revue.

![Maquette ciblée du bandeau et des commandes Flow](flow-project-header-inline.png)

## Spécification

- Écran : panneau partagé **Navigateur**, mode Flow, capture utilisateur à 1930 × 1025; la maquette est cadrée sur les 330 premiers pixels pour montrer le shell, le bandeau et les commandes affectés.
- Garder l’icône, le titre **Navigateur intégré**, le texte d’aide, **Favoris** et **Ouvrir**.
- Sur les fenêtres larges, placer dans le bandeau, à droite du titre, les libellés **FLOW** et **PROJET CIBLE**, le titre exact du projet puis le message d’avertissement exact de la capture.
- Garder **Sélectionner les médias** et **Importer (0)** dans la carte sous le bandeau, toujours désactivés quand les données métier du projet ne sont pas importées.
- Garder les deux lignes d’état sous cette carte. Ne changer ni l’association du projet ni les préconditions d’import.
- À partir de 1400 points, loger la référence Flow entre le titre et les commandes du bandeau. En dessous, conserver le contexte Flow dans sa carte sous le bandeau pour laisser de la place aux contrôles.

**Suivi du 14 octobre :** la demande de déplacer les actions média vers le bandeau remplace la règle « garder les boutons dans la carte » sur les fenêtres larges. Voir la [spécification actualisée des actions Flow](../flow-media-actions-header-2026-10-14/README.md). Les docks compacts conservent la carte et ses commandes.

**Règle supersédée :** l’audit du 14 octobre a observé un viewport actif de 1280 points où le seuil historique de 1400 maintenait la carte empilée. Le code courant utilise 1200 points; la [capture post-build](../navigator-error-feedback-2026-10-14/post-build-native-1280x820.png) confirme le contexte compact à cette taille.

## Comparaison pré-code

Dans `src/sites.rs`, `browser_panel_header_ui` dessine le titre et les deux actions, puis `compact_browser_ui` appelle `FlowBrowser::browser_panel_controls_ui` plus bas. Dans `src/sites/flow_browser/ui.rs`, le bloc **FLOW / PROJET CIBLE**, le titre et son avertissement précèdent les boutons de média dans une carte. La capture confirme ce placement et les textes visibles, mais ne permet pas d’identifier le build. La maquette garde les libellés et états, et déplace seulement le contexte du projet dans la rangée du bandeau.

Cette image est une composition déterministe annotée depuis la capture fournie, pas une capture du binaire après modification. Les libellés, la hiérarchie et l’état des contrôles ont été relus contre la capture et le code avant l’implémentation.

## Revue après implémentation

`browser_panel_header_ui` intègre le contexte Flow quand le viewport atteint 1200 points; `FlowBrowser::project_context_ui` conserve son ancien empilement en dessous de ce seuil. Cette valeur remplace les 1400 points de la proposition pré-code, qui laissait la fenêtre active de 1280 points empilée. Les blocages du projet suivent le [bandeau inférieur](../navigator-error-feedback-2026-10-14/README.md). Les boutons média suivent la [spécification d’actions actualisée](../flow-media-actions-header-2026-10-14/README.md).

Une première build `gui-diagnostics` a réussi avec SHA-256 `cb3d199cdaa2e43470824865bb55759c4690b30b5321f20b01b10c999a598aec`, avant l’intégration des changements simultanés sur les actions média et les retours d’erreur; elle ne valide donc pas l’état actuel combiné. La capture source n’identifie pas son build. Lors de cette première revue, `agent-control status` ne trouvait aucune fenêtre active. Le scénario de capture existant `sites-flow` ouvre Sites et médias; ses deux images sous [`post-build-cb3d199`](post-build-cb3d199/CAPTURE-NON-PROBANTE.md) sont explicitement écartées. Le second build destiné à étendre les scénarios de capture n’a pas franchi la garde mémoire du scheduler (9 492 Mio libres, 11 264 Mio requis); il a été arrêté sans activation. La suppression des deux captures erronées a été refusée par la revue automatique, donc leur dossier contient une note expliquant qu’elles ne constituent pas une preuve.

### Audit de la fenêtre live — 14 octobre 2026

Une capture egui de la fenêtre active à 1920 × 1005 (SHA-256 `982e0c916d5a400b0581aeea10aee068ec4d6db884ebd5c346c5deeb069b1539`) confirme que le contexte projet tient dans le bandeau. Elle a révélé deux défauts dans le binaire observé : les boutons média étaient dans l’ordre visuel inverse et la garde permanente d’import apparaissait une seconde fois dans le bandeau inférieur. Le code source a été corrigé : la rangée RTL utilise la variante de boutons RTL et le collecteur des erreurs temporaires omet la garde déjà affichée auprès du projet.

Cette capture précède ces deux corrections. Le build diagnostique après correction a réussi, SHA-256 `e98c63bb7751091e142816c8f6b5e34115eb82c9bd7f1a0382fb080aaebad02a`; il faut relancer l’application pour charger ce binaire. L’ancienne fenêtre est restée ouverte, donc aucun rendu post-correction n’a été capturé. `rustfmt --check` et les vérifications `git diff --check` passent sur les trois fichiers Rust concernés. Aucun test n’a été lancé.

### Suivi utilisateur — blocage déplacé au bandeau inférieur — 14 octobre 2026

La demande plus récente déplace aussi le blocage permanent des données métier vers le bandeau inférieur du plein écran **Navigateur**. Elle remplace, pour cette surface seulement, la règle antérieure qui gardait le blocage auprès du titre du projet. Le dock compact conserve son avertissement local. Voir la [maquette révisée](../navigator-error-feedback-2026-10-14/README.md), qui compacte FLOW et le projet cible en une ligne et retire l’aide générique sous le titre.
