# Maquettes de Track Content Desktop

Correction ciblée du 10 octobre: [titre d’accueil adaptatif](resize-fix-2026-10-10/README.md), maquette créée et revue avant le correctif du chevauchement avec le bouton. Le [rapport de validation](../../memory/2026-10-10/desktop-cef-white-render.md) lie les captures natives avant/après.

## Navigateur unique — 9 octobre 2026

La [maquette du navigateur intégré](sites-browser-2026-10-09/README.md) répond aux captures rejetant le cadre Chrome, la marge grise et les problèmes de frappe/collage. Elle conserve les commandes natives; le document du site occupe tout le panneau. La comparaison code/captures et la revue de l’image sont consignées. La nouvelle vue CEF reste à observer en fenêtre; cette maquette ne prouve pas une connexion Google.

## Dock Navigateur — commandes médias près de « Aller » — 10 octobre 2026

La [maquette, l’audit et la preuve native après implémentation](sites-browser-controls-2026-10-10/README.md) retirent « Connexion Google » du dock Navigateur et déplacent « Sélectionner les médias » et « Importer (N) » sur la ligne d’adresse, à côté de « Aller ». Le test natif confirme le rendu du dock et 240 mouvements continus de redimensionnement sans viewport blanc.

## Refonte complète — 8 octobre 2026

La demande couvre toutes les interfaces natives de Track Content Desktop. Le shell natif « Outils web », sa WebView2 et ses docks restent inclus; les pages métier React `/tools` sont explicitement laissées de côté à la demande de l’utilisateur. La galerie de base v5 comprend 37 vues : destinations, ressources Stickman, 18 modules, navigation et docks. Les variantes auditées v5.1 à v5.20 ajoutent des états de modules, le registre des projets et le journal unifié des opérations/résultats. La v5.18 Scripts agents est maintenant implémentée en catalogue trois zones et parcours séparé de précontrôle/confirmation/résultats. La tranche v5.21 reprend Nouvelle production en catalogue de recettes, préparation gardée, graphe de dépendances et revue humaine; v5.22 refond Paramètres, v5.23 l’Accueil, v5.24 le journal Opérations, et v5.25 les états initiaux de Compilation rapide. La v5.26 redessine Vectorize en atelier de ressources, aperçu et inspecteur après comparaison des captures fraîches. Les écrans qui exigent un projet ne doivent pas être débloqués en modifiant les données de production. À la demande du 8 octobre, les destinations primaires sont déplacées dans le rail; le catalogue des modules s’ouvre depuis l’entrée `Modules`.

La v5.21 est maintenant implémentée dans l’écran natif Nouvelle production : catalogue, brief gardé, plan réel et revue humaine séparée. Les captures après implémentation couvrent les états de catalogue et de brief, avec et sans projet synthétique, à 1600 × 1000 et à 980 × 680. Le rendu d’un plan persistant et de sa revue reste à vérifier. Voir les [captures et leurs limites](refonte-2026-10-08/v5.21-production-flow/README.md).

**Statut après comparaison utilisateur — v1 à v4 ne sont pas des références d’implémentation.** V1 inventait ou omettait des états. V2 corrigeait les données tout en gardant la même géométrie. V3 et v4 ont ensuite conservé les bandes, la répartition en colonnes et les docks de l’existant; l’utilisateur a signalé que cela ne constituait pas une refonte de zéro. La v5 sert de référence de shell; les reprises page par page sont comparées au code et aux captures avant implémentation. La refonte globale reste en cours. Le [rapport de comparaison](refonte-2026-10-08/COMPARISON-AUDIT.md) contient les captures comparées et les écarts.

### Proposition v5 — Focused Workspace

La v5 retire la colonne de catalogue persistante, fusionne les menus et les onglets dans un bandeau de commandes, garde les destinations sur le rail, et déploie le catalogue sur demande. L’accueil conserve projet, identifiants, exécutions, erreurs, actions, menu du Terminal et autres états observés.

- [Accueil v5 avec Terminal et menu](refonte-2026-10-08/v5-focus-workspace/native/home-active-terminal-menu.png)
- [Bibliothèque déployée depuis le rail](refonte-2026-10-08/v5-focus-workspace/native/module-library-open.png)
- [Galerie des 18 modules natifs v5](refonte-2026-10-08/v5-focus-workspace/native/modules-v5-contact-sheet.png)
- [Galerie des panneaux v5](refonte-2026-10-08/v5-focus-workspace/native/docks-v5-contact-sheet.png)
- [Spécification v5 et correspondance par écran](refonte-2026-10-08/v5-focus-workspace/implementation-spec.md)
- [Reprise v5.1 — Voix et preuves de contexte actif](refonte-2026-10-08/v5.1-audited-workspaces/README.md)
- [Reprise v5.2 — Nouvelle production avec le profil réellement sélectionné](refonte-2026-10-08/v5.2-audited-production/README.md)
- [Reprise v5.3 — Capture vidéo source avec composition réorganisée](refonte-2026-10-08/v5.3-audited-captures/README.md)
- [Reprise v5.4 — Texte dynamique avec éditeur, scène verticale et inspecteur](refonte-2026-10-08/v5.4-audited-dynamic-text/README.md)
- [Reprise v5.5 — Paroles et transcription en poste de revue à trois zones](refonte-2026-10-08/v5.5-audited-speech/README.md)
- [Reprise v5.6 — Pipeline audio Audacity avec source, prises et décisions](refonte-2026-10-08/v5.6-audited-audacity/README.md)
- [Reprise v5.7 — Transitions CapCut en console d’audit et de préparation](refonte-2026-10-08/v5.7-audited-capcut/README.md)
- [Reprise v5.8 — Quiz vidéo avec script, aperçu structurel et séquence](refonte-2026-10-08/v5.8-audited-quiz-video/README.md)
- [Reprise v5.9 — Animation des captures CapCut en poste de travail trois zones](refonte-2026-10-08/v5.9-frame-animation-studio/README.md)
- [Reprise v5.10 — Conversion des légendes CapCut en parcours de contrôle](refonte-2026-10-08/v5.10-caption-conversion-console/README.md)
- [Reprise v5.11 — Assemblage Vidéo A + Vidéo B en atelier de comparaison](refonte-2026-10-08/v5.11-comparison-edit-suite/README.md)
- [Reprise v5.12 — Motion Studio avec bibliothèque, scène centrale et inspecteur](refonte-2026-10-08/v5.12-motion-canvas/README.md)
- [Reprise v5.13 — Atelier HyperFrames avec catalogue, fiche, storyboard et contrôle](refonte-2026-10-08/v5.13-hyperframes-workshop/README.md)
- [Reprise v5.14 — Compilation rapide avec états actif et projectless corrigés](refonte-2026-10-08/v5.14-compilation-control/README.md)
- [Reprise v5.15 — Variations visuelles en poste de travail médias et surveillance](refonte-2026-10-08/v5.15-visual-variation-workbench/README.md)
- [Reprise v5.16 — Classification des médias en registre et filtres](refonte-2026-10-08/v5.16-media-catalog-studio/README.md)
- [Reprise v5.17 — Dossiers et prompts en atelier documentaire, import et notes protégées](refonte-2026-10-08/v5.17-dossier-studio/README.md)
- [Reprise v5.18 — Scripts agents en catalogue, précontrôle et suivi des commandes natives](refonte-2026-10-08/v5.18-agent-script-ops/README.md)
- [Reprise v5.19 — Registre des projets, création gardée et import natif](refonte-2026-10-08/v5.19-project-control/README.md)
- [Reprise v5.24 — Opérations et résultats en journal et inspecteur natifs](refonte-2026-10-08/v5.20-operations-desk/README.md)
- [Reprise v5.21 — Nouvelle production en catalogue, brief gardé et revue de plan](refonte-2026-10-08/v5.21-production-flow/README.md)
- [Reprise v5.22 — Paramètres réorganisés avec contrôles vérifiés](refonte-2026-10-08/v5.22-verified-preferences/README.md)
- [Reprise v5.23 — Accueil agents en centre de pilotage projectless](refonte-2026-10-08/v5.23-agent-control-room/README.md)
- [Reprise v5.25 — Compilation rapide, garde et atelier d’inspection initiale](refonte-2026-10-08/v5.14-compilation-control/README.md)
- [Reprise v5.26 — Vectorize en atelier de ressources, aperçu et inspecteur](refonte-2026-10-08/v5.26-vectorize-canvas-workspace/README.md)
- [Proposition v4 — accueil seulement, shell insuffisamment distinct](refonte-2026-10-08/v4-production-board/README.md)
- [Galerie v3 — historique, shell insuffisamment distinct](refonte-2026-10-08/v3-command-workbench/README.md)

- [Galerie initiale native et web — archivée/rejetée](refonte-2026-10-08/GALLERY.md)
- [Audit des écarts entre captures et maquettes](refonte-2026-10-08/COMPARISON-AUDIT.md)
- [Spécification initiale — gate suspendu jusqu’à la reprise fidèle](refonte-2026-10-08/implementation-spec.md)
- [Accueil natif initial — maquette rejetée](refonte-2026-10-08/native/home.png)
- [Accueil web `/tools` initial — maquette rejetée](refonte-2026-10-08/web/dashboard-setup.png)

### Reprise fidèle v2 — travail en cours

Les huit premiers états ont été reconstruits depuis les captures natives et les propriétaires de contrôles. Cette tranche montre l’accueil avec le projet actif, le navigateur docké/agrandi, le Terminal à droite/en bas, Ports, l’infobulle du rail, la récupération de `/tools` et le profil de production « Explication de données ». **Elle reste une étape de fidélité, pas la refonte finale** : l’audit relève que le shell et le découpage de l’accueil restent trop proches de l’existant. Les autres pages de destination, les modules et toutes les routes web restent à maquetter avant l’implémentation.

- [Galerie v2 et preuves](refonte-2026-10-08/source-faithful-v2/README.md)
- [Accueil v2 avec projet actif et Terminal](refonte-2026-10-08/source-faithful-v2/native/home-active-terminal-right.png)
- [Navigateur v2 agrandi](refonte-2026-10-08/source-faithful-v2/native/browser-expanded.png)
- [Ports v2 dans le panneau inférieur](refonte-2026-10-08/source-faithful-v2/native/terminal-bottom-ports.png)
- [Nouvelle production v2 · profil données](refonte-2026-10-08/source-faithful-v2/native/production-profile-data.png)
- [Capture diagnostique actuelle de Paroles et transcription](refonte-2026-10-08/observations/build-current/speech-current.png)

Les images générées sont des propositions de structure, pas des captures de l’application. Les captures `*-current.png` associées documentent le build observé. La direction antérieure et les brouillons rejetés ci-dessous restent archivés à titre d’historique.

Direction antérieure : retravailler la présentation de l’interface native en conservant les écrans métier existants. Le retour utilisateur du 3 octobre 2026 juge la proposition visuelle peu jolie et peu professionnelle. Ces images historiques sont des références de conception, pas une description du code actuel.

## Ajustement ciblé — commandes du terminal — 8 octobre 2026

![Panneau Terminal avec actions iconographiques et sans commandes de position](refonte-2026-10-08/native/terminal-controls.svg)

La capture utilisateur du panneau Terminal sert de référence d’écran. Cette proposition retire les boutons de position du bandeau, garde le choix de position dans les préférences, et remplace les libellés d’action par des icônes avec infobulles françaises au survol. L’état illustré est une session PowerShell active.

- [Spécification et correspondance icône/action](refonte-2026-10-08/observations/terminal-controls.md)
- [Référence UI/UX canonique](../../native/track-content-desktop/docs/interface-ui-ux-reference.md)

## Ajustement ciblé — rail de navigation — 8 octobre 2026

![Rail de navigation réduit aux icônes avec l’infobulle « Projets » au survol](refonte-2026-10-08/native/navigation-rail-icons.svg)

La capture du build précédant cette modification sert de base. Le rail conserve ses destinations et leurs icônes, mais n’affiche plus les noms en permanence; le libellé apparaît dans une infobulle au survol. Le panneau de navigation voisin garde ses textes.

- [Spécification et correspondance icône/destination](refonte-2026-10-08/observations/navigation-rail-icons.md)
- [Référence UI/UX canonique](../../native/track-content-desktop/docs/interface-ui-ux-reference.md)

## Itération 2 — shell demandé

![Accueil avec barre de menu, onglets et trois icônes](02-shell-menus-onglets-brouillon.png)

**Exploration visuelle antérieure — à retravailler.** Conserver les éléments de shell et le contenu pour analyse; revoir la composition et la direction graphique. La navigation textuelle et les modules doivent rester accessibles dans le panneau adjacent. L’icône Paramètres ne doit pas suggérer une page déjà conçue.

- [Brief et règles proposées pour les onglets](02-shell-menus-onglets-brief.md)
- [Itération précédente : accueil sans menu ni onglets](01-accueil-brouillon-pour-revue.png)
- [Analyse UI/UX complète](../../native/track-content-desktop/docs/interface-ui-ux-reference.md)

## Référence utilisateur à auditer — 3 octobre 2026

![Proposition utilisateur conservée comme inventaire, apparence rejetée](03-interface-proposition-utilisateur.png)

**À utiliser comme référence de contenu, avec son apparence à retravailler.** L’image est conservée pour vérifier les options, libellés et contenus à préserver lors d’une nouvelle maquette.

## Première génération — accueil — 3 octobre 2026

![Première génération de l’accueil Track Content Desktop](04-accueil-premiere-generation.png)

**Statut :** premier brouillon généré avec l’outil intégré imagegen; pas encore revu par l’utilisateur ni transposé dans l’application. La hiérarchie est plus nette et les éléments de shell sont présents. Point à corriger à la prochaine passe : le CTA de création est répété (`Créer un plan agent` puis `Préparer un plan agent`). L’image utilisateur `03-interface-proposition-utilisateur.png` a servi de référence de contenu et de navigation, pas de style. Le prompt exact est conservé ci-dessous; le prompt maître et les règles de revue sont dans la [référence UI/UX](../../native/track-content-desktop/docs/interface-ui-ux-reference.md).

### Prompt exact utilisé

```text
Use case: ui-mockup
Asset type: first high-fidelity desktop application mockup for review
Primary request: redesign the supplied Track Content Desktop home screen as a polished, calm, professional native Windows application. Image 1 is a content and navigation reference only; do not imitate its styling. Preserve the established shell elements and real labels, while improving hierarchy, contrast, spacing, and action priority.
Composition: 16:10 desktop window, native Windows title bar, compact menu row with exactly “File”, “Edit”, “View”, “Help”, then three app tabs: “Accueil agents” selected, “Projets et import”, “Nouvelle production”. Left icon rail has exactly three labeled items: “Accueil”, “Projet”, “Paramètres”. Next to it, a distinct readable navigation panel with “TRACK CONTENT”, existing destinations “Accueil agents”, “Projets et import”, “Importer les projets”, “Nouvelle production”, “Opérations et résultats”, “Sites et médias”, a search field “Rechercher un module ou une ressource…”, then grouped module links. Show some exact module labels clearly, including “Paroles et transcription”, “Capture vidéo source”, “Nettoyage voix off”, “Pipeline audio Audacity”, “Transitions CapCut”, “Motion”, “Texte dynamique”, “Quiz vidéo”, “Scripts agents”, “Dossiers et prompts”; keep remaining modules accessible lower in the scroll list, without duplicating a full module-card catalog on the home screen.
Main home content: heading “Espace de production des agents”, short subtitle. A compact project context panel marked “DÉMONSTRATION” showing “Diagnostic natif — Fixture synthétique”, “projectId gui-fixture”, “draftId CapCut : GUI-FIXTURE-DRAFT”, with IDs in subdued secondary text. One unmistakable solid blue primary button “Créer un plan agent”. Other existing actions “Projets et import”, “Voir les exécutions”, “Consulter les ressources stickman”, “Actualiser le suivi” appear as quieter secondary actions, not five equal outline buttons. Section “Pilotage agent” has aligned cards “Plan et tâches” with an honest empty state and one next action, and “Exécutions récentes” with “0 exécution(s) de scripts · 0 active(s)” and “Aucune exécution de script récente”. Below, “Échecs et validations à reprendre” has a calm empty state, no fake alert.
Style: professional software-product design, clear typography similar to Segoe UI, generous consistent spacing, restrained neutral surfaces, background #F5F7FA, white cards, dark readable text #111827, secondary text #4B5563, subtle borders #E2E8F0, one blue accent #2563EB used mainly for the primary action, clear active navigation, consistent simple line icons, low visual noise. Preserve exact labels as written.
Constraints: desktop application, not a website or browser. Keep menu closed. Do not add an AI chat, recent-files panel, timeline editor, invented settings page, fictional metrics, extra navigation destinations, extra projects, or new modules. Do not use pale lavender text, cyan outlines around every control, oversized empty card grids, duplicated module catalogs, dense tiny copy, or decorative gradients. No logos or watermark beyond the simple existing app name.
```

## Brouillons rejetés

Les trois premières images sont conservées comme archive, mais rejetées comme propositions produit. Elles ajoutaient notamment un chat IA et des vues ou commandes hypothétiques. Ne pas les utiliser comme référence visuelle ni comme base de génération.

- [01-accueil.png](brouillons-non-valides/01-accueil.png)
- [02-chat-et-suggestions.png](brouillons-non-valides/02-chat-et-suggestions.png)
- [03-nouvelle-production.png](brouillons-non-valides/03-nouvelle-production.png)

## Audit Sites — état d’erreur des favoris — 8 octobre 2026

La proposition [load-error-state.svg](sites-favorites-audit-2026-10-08/load-error-state.svg) garde la navigation disponible lorsque le stockage des favoris échoue, conserve l’erreur visible, propose une nouvelle tentative et suspend l’édition pour préserver les données. Voir le [brief et la correspondance des contrôles](sites-favorites-audit-2026-10-08/brief.md). Cette image propose un état d’erreur; la preuve de rendu courant vient d’une capture du build natif.

La capture native du gestionnaire a montré que les glyphes `↑` et `↓` de réorganisation sont rendus comme des carrés vides sur ce poste. La proposition [manager-order-controls.svg](sites-favorites-audit-2026-10-08/manager-order-controls.svg) les remplace par **Monter** et **Descendre**, en conservant l’ordre et les autres commandes. Voir le [brief de correction](sites-favorites-audit-2026-10-08/manager-order-controls.md).

Cette correction est appliquée et vérifiée dans la [capture native du gestionnaire corrigé](../../work/sites-favorites-audit-2026-10-08/favorites-manager-corrected.png). Le rapport d’[audit Sites et favoris](../../native/track-content-desktop/docs/desktop-hybrid-validation.md) contient aussi les captures de l’écran normal et de l’erreur de stockage.


