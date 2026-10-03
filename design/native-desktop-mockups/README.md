# Maquettes de Track Content Desktop

Direction en cours : retravailler la présentation de l’interface native en conservant les écrans métier existants. Le retour utilisateur du 3 octobre 2026 juge la proposition visuelle peu jolie et peu professionnelle. Conserver comme contraintes de shell les onglets, la barre `File / Edit / View / Help` et le rail limité à Accueil, Projet et Paramètres; revoir le style de la proposition. Ces images sont des références de conception, pas une description du code actuel.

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
