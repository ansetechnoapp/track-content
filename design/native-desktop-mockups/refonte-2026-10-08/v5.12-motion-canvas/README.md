# v5.12 — Motion Studio

Nouvelle composition du module Motion natif : la bibliothèque de séquences est séparée de la scène, l’aperçu prend le centre et les réglages deviennent un inspecteur. La passe couvre l’état actif sans séquence, le preset existant « Maison · 5 s pro », ses réglages de style et la garde sans projet.

![Motion actif, sans séquence sélectionnée](native/motion-library-empty-active.png)

![Preset Maison · 5 s pro, réglages de contenu](native/motion-house-preset-content.png)

![Preset Maison · 5 s pro, style et timing](native/motion-house-preset-style.png)

![Motion sans projet actif](native/motion-needs-project.png)

Les captures du build courant, l’audit code–capture–maquette et les écarts proposés sont décrits dans [implementation-notes.md](implementation-notes.md). Les captures sources et les empreintes des PNG figurent dans [le manifeste](../observations/build-current/module-motion-current-v512-manifest.json).

Les valeurs du preset sont celles du modèle embarqué. La vue preset illustre l’action native « Preset pro · Maison 5 s »; ce n’est pas l’état de la fixture capturée. Aucun média ni rendu n’est simulé. Le canevas 9:16 et les onglets Contenu/Style/Médias sont des propositions à valider, pas des contrôles actuels. React métier `/tools` reste hors périmètre; la navigation native et les docks restent dans le périmètre général.
