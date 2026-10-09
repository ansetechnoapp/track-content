# Pause de la refonte des interfaces natives et reprise — 9 octobre 2026

## Contexte

La refonte générale des interfaces frontend de Track Content Desktop a été engagée avec une demande de repartir du code natif existant et de ne pas présenter les anciennes vues avec quelques retouches. Après comparaison des captures de l’application réelle et des propositions, l’utilisateur a demandé d’exclure la refonte de la route métier React `/tools`, puis a demandé une pause des générations et de l’exploration des interfaces. La pause concerne la suite du travail, pas l’abandon de l’objectif général.

## Décisions et portée

- La tranche effectivement codée dans cette session est l’écran **natif Scripts agents v5.18**. Elle est construite depuis les commandes et le registre réels; ce n’est pas une refonte générale achevée.
- La route métier React `/tools` est explicitement hors périmètre et n’a pas été modifiée. La WebView2 « Outils web » du shell Desktop est une surface native distincte; son éventuel travail reste à reprendre et à clarifier dans le cadre général.
- La vérité visuelle est le code natif et ses captures diagnostiques. Une maquette générée sert de référence de conception; ses états fictifs ne prouvent pas que l’écran, les données ou le parcours existent dans l’application.
- Pour v5.18, le catalogue affiche le compte courant du registre (97 actions), calculé dynamiquement. L’ancien nombre 95 sur les maquettes ne doit pas être recopié.
- Le parcours livré sépare Catalogue, Précontrôle, Confirmation et Résultats; la sélection est organisée par famille/action/fiche et s’adapte à une fenêtre étroite. Les valeurs `hidden` et le contexte projet ne sont pas éditables dans le formulaire.
- Un plan est lié au projet exact, à l’action et aux paramètres résolus. Toute modification de contexte l’invalide. L’autorisation commence décochée; les reçus tardifs sont corrélés à une demande unique et ignorés si le contexte a changé. Le retour à l’étape précédente annule l’attente locale.
- Les changements d’étape restent immédiats. La transition de 120–160 ms n’est qu’une proposition; aucune animation ni préférence de réduction du mouvement n’a été livrée pour cette page.
- Aucun plan, accord, script ou rendu n’a été créé ou lancé.

## Images et références à conserver

Les deux collections ont des rôles différents et doivent rester distinguées :

1. **Propositions de conception** — les PNG/SVG sous [`design/native-desktop-mockups/refonte-2026-10-08/native/`](../../design/native-desktop-mockups/refonte-2026-10-08/native/) et les dossiers versionnés `v5.*` sont des pistes visuelles, pas la preuve du code livré. Pour Scripts agents, les propositions à comparer sont `v5.18-agent-script-ops/native/scripts-catalogue-three-pane.png`, `scripts-preflight-desktop-approval.png` et `scripts-execution-and-logs-simulated.png`; la dernière image contient un état d’exécution fictif.
2. **Rendu natif observé** — [`observations/build-current/README.md`](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/README.md) est l’inventaire des captures du binaire, de leurs états et de leurs limites. Les planches [`native-surfaces-contact-sheet.png`](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/native-surfaces-contact-sheet.png) et [`modules-contact-sheet.png`](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/modules-contact-sheet.png) aident à retrouver les surfaces; elles ne remplacent pas la lecture de la capture individuelle.
3. **Comparaison Scripts agents v5.18** — la baseline réelle est [`module-scripts-current-v518-before.png`](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-before.png). Les captures du build après code sont [`module-scripts-current-v518-active-final.png`](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-active-final.png) (1600 × 1000), [`module-scripts-current-v518-projectless-final.png`](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-projectless-final.png) (1600 × 1000) et [`module-scripts-current-v518-active-narrow-final.png`](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-active-narrow-final.png) (980 × 680). Le [manifeste avec hashes et états](../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-implementation-manifest.json) relie ces images au build `gui-diagnostics` SHA-256 `ab7e29dfc6b12860ee4707f823e60b4e1b92f1c1441b6dcebd40459788370826`.
4. **Autres tranches natives déjà documentées** — reprendre leurs images et manifestes dans le même inventaire, notamment Nouvelle production v5.21, Paramètres v5.22, Accueil v5.23, Opérations et résultats v5.24, Compilation rapide v5.25 et Vectorize v5.26. Les variantes avant/après, projectless, actives et étroites ne couvrent pas toutes les étapes métier.
5. Les captures fournies dans la conversation montrent le thème sombre et le shell natif avec panneaux Terminal/WebView; elles ont servi de références visuelles. Leurs sources étaient des fichiers temporaires `AppData/Local/Temp`, donc l’inventaire durable du dépôt ci-dessus doit être utilisé pour reprendre le travail. Vérifier le thème sombre lors d’une prochaine capture réelle.

## Travail restant à la reprise

- Reprendre l’audit écran par écran depuis le code natif et l’inventaire des captures, sans générer de nouvelles maquettes avant de rouvrir explicitement cette étape.
- Distinguer pour chaque écran l’état réellement livré, l’image de référence, les états non couverts et le travail à faire; compléter le redesign natif restant plutôt que d’inférer la parité depuis un contact sheet.
- Pour Scripts agents v5.18, capturer et valider les étapes post-catalogue : précontrôle, confirmation/réception, exécution, annulation, erreurs, journaux, historique et reprise. Vérifier en particulier le rejet d’un reçu asynchrone périmé. La compilation seule ne valide pas ces parcours.
- Réexaminer thème sombre, dimensions usuelles et étroites, accessibilité clavier et préférence de réduction du mouvement avant de décider d’un motion livré.
- La surface native WebView2/Outils web et ses docks restent à examiner selon la portée générale, sans redessiner la route React métier `/tools`.
- Aucun résultat ne doit être annoncé comme refonte complète tant que les autres interfaces et leurs parcours ne sont pas traités.

## Vérifications déjà faites et limites

Pour la tranche Scripts agents v5.18, `cargo check --locked --jobs 2` et `cargo build` avec `gui-diagnostics` passent; `rustfmt --check` sur `script_ui.rs` et `app_state.rs`, ainsi que `git diff --check`, passent. Les trois captures après code ont été inspectées visuellement et leurs empreintes sont dans le manifeste. Aucun test n’a été lancé. Aucun script réel, action, approbation, annulation ou rendu n’a été exercé; la fixture est synthétique, sans média ni vrai brouillon. Les captures après valident principalement la disposition du catalogue; elles ne valident pas les étapes postérieures. Le thème Auto s’est affiché clair et ne reproduit donc pas le thème sombre des captures utilisateur.

Les notes de détail v5.18 restent dans [`README.md`](../../design/native-desktop-mockups/refonte-2026-10-08/v5.18-agent-script-ops/README.md) et [`implementation-notes.md`](../../design/native-desktop-mockups/refonte-2026-10-08/v5.18-agent-script-ops/implementation-notes.md). Les PNG diagnostiques peuvent être ignorés par Git selon les règles du dépôt; ne pas modifier les règles d’ignore pour les ajouter.
