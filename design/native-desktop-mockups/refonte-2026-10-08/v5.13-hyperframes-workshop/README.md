# v5.13 — Atelier HyperFrames

La page native HyperFrames est séparée de Motion Studio. La proposition remplace son formulaire long par un atelier à vues dédiées : catalogue, fiche modèle, storyboard et contrôle/résultats. Elle couvre aussi la chaîne multi-outils et la garde sans projet.

![Fiche active HyperFrames](native/templates-workspace-active.png)

![Catalogue HyperFrames](native/templates-catalog-browser.png)

![Storyboard vide de 60 emplacements](native/templates-storyboard-empty.png)

![Précontrôle et sorties vides](native/templates-control-empty.png)

![Détail d’une chaîne multi-outils](native/templates-pipeline-detail.png)

![Garde sans projet actif](native/templates-needs-project.png)

La [correspondance code–capture–maquette](implementation-notes.md) explique les valeurs par défaut, les contrôles et les actions gardées. Les captures du build actuel et leurs empreintes figurent dans [le manifeste](../observations/build-current/module-motion-templates-current-v513-manifest.json).

L’état actif illustré est la fixture diagnostique `gui-fixture` / `GUI-FIXTURE-DRAFT`, sans média ni brouillon enregistré. Les 60 emplacements, 0 image, 30 secondes, 9:16, accent `#ff426d`, fond `#101828` et qualité `Aperçu · 540p` viennent du modèle courant. La vue pipeline est un exemple de catalogue, pas une étape lancée. La zone de résultats vide est proposée; aucun rendu ou artefact n’est simulé. Les pages métier React `/tools` restent hors périmètre.
