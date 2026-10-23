# Spécification — Pipeline audio Audacity

Cette spécification conserve la disposition avant et décrit la disposition implémentée dans `audacity_module_screen`. Les captures natives après proviennent du bundle reconstruit le 23 octobre 2026; le manifeste post-build conserve ses empreintes et ses états de dock.

## Page, contexte et preuve

- **Page :** module natif `audio`, titre visible `Audio · Audacity`.
- **Route :** `selected_tool_id == "audio"` → `audacity_module_screen`.
- **Viewport :** 1 280 × 820 points/pixels.
- **Projet :** `Une minute pour commencer`.
- **Identité :** `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be2957d`; `draftId` `94D1C057-99FA-46FE-BF50-E5D052FBC705`.
- **Sources :** captures live [avant sans dock](before-no-right-panel-live.png), [avant avec dock](before-right-panel-live.png), [après sans dock](after-live-no-right-panel.png) et [après avec dock](after-live-right-panel.png); code courant dans `module_router.rs`, `audacity_ui.rs`, `app_state.rs`, `tool_catalog.rs`, `shell_ui.rs`.
- **Build après :** bundle `caebfbb9a2d3e3053d61a950296a1e13a7990ce44916082875c486f527769fc6`; SHA-256 exécutable `de6dccbeaa71e248b2ea4f410ec8931391ad8361dfa771288b17b1fae1323a01`.
- **Limite :** le snapshot `agent-control snapshot` identifie son périmètre comme `egui_framebuffer`; il ne donne pas les pixels du contenu WebView/CEF.

## Avant : disposition constatée

Le projet actif occupe la carte supérieure gauche, face à l’étape `1 · Projet Audacity et piste` dans la colonne droite. Une seconde rangée place `2 · Surveillance et prises` face à `3 · Écoute et décisions`. `4 · Ajouter à CapCut` occupe ensuite toute la largeur.

Dock masqué, ces deux rangées forment une grille 2 × 2. Dock affiché, la fenêtre garde 1 280 × 820, mais le dock prend la zone droite à partir de x = 496; il reste environ 421 px entre la bibliothèque à x = 75 et le dock. La grille continue alors de partager le module en deux colonnes, ce qui resserre les textes et les contrôles de l’étape 1 et de la décision audio.

## Après implémenté : hiérarchie et disposition

### Shell commun

Conserver la barre de titre Windows, les menus, les onglets, la bibliothèque native à gauche et le contrôle de visibilité du dock droit. Garder les couleurs claires et les styles de panneau actuels. Le dock visible reste le même panneau Browser/Flow.

### En-tête de page

Garder les chaînes existantes :

- `Audio · Audacity`
- `Parcours guidé de la prise Audacity vers une nouvelle piste CapCut, avec états et identifiants repris automatiquement.`
- `Toutes les commandes restent allowlistées; chaque écriture conserve son précontrôle et son approbation Desktop.`

Déplacer le bloc `Projet Desktop actif` en une bande pleine largeur avant les étapes. Montrer le titre, la ligne `projectId`, la ligne `draftId CapCut : …` et le bouton `Choisir le projet Desktop…`.

### Repère d’étape non cliquable

Ajouter quatre repères numérotés, sans clic ni changement d’état :

1. `Projet Audacity et piste`
2. `Surveillance et prises`
3. `Écoute et décisions`
4. `Ajouter à CapCut`

L’étape accentuée est calculée depuis l’état existant, sans clic ni persistance : étape 1 si fichier/titre/lien Audacity n’est pas prêt; étape 2 si le lien existe mais aucun run n’est sélectionné; étape 3 si un run est sélectionné mais pas approuvé; étape 4 après approbation du run. Dans les captures après, aucun fichier `.aup3` ni lien Audacity n’est chargé, donc l’étape 1 est accentuée.

### Quatre bandes de travail

**1 · Projet Audacity et piste**

- Contrôles actifs : `Choisir un fichier .aup3…`, `Contrôler Audacity`, `Relire la liaison`.
- Version sélectionnée : `3.7.x`; le menu garde aussi `4.x`.
- Aide exacte : `Choisis le .aup3 exact à surveiller. Le fichier ne sera ni déplacé ni renommé.`
- Contrôles désactivés : `Lire les pistes et l’empreinte`, `Précontrôler le lien`.
- Aucun chemin, piste, nom ou hash n’est affiché tant qu’ils ne sont pas obtenus.

**2 · Surveillance et prises**

- Actifs : `Actualiser l’état et les prises`, `Arrêter la surveillance…`.
- Désactivé : `Démarrer la surveillance…`, car aucune liaison n’est chargée.
- Aucun état de watcher, run ou résultat n’est inventé. Ne pas montrer `Charger les sorties du run` dans cet état; ce bouton n’est pas dans la carte de workflow actuelle.

**3 · Écoute et décisions**

- Sélecteur : `Variante à écouter puis choisir` / `Choisir une variante prête…`.
- Avertissement : `Aucune variante n’est encore prête pour cette prise.`
- Case audio : `J’ai écouté et j’approuve l’audio de cette variante`, décochée.
- Case transcription désactivée : `Transcription incomplète : pas d’approbation de texte possible`.
- Garder le rappel exact : `L’approbation transcription n’est transmise que si elle est cochée; l’action conserve en plus la confirmation Desktop avant écriture.`
- Désactivé : `Enregistrer ces décisions…`.

**4 · Ajouter à CapCut**

- Le projet/draft cible est lié et le code ne montre pas l’avertissement de liaison bloquante dans cette capture.
- `Précontrôler l’ajout CapCut` et `Ajouter à la fin de la timeline…` restent désactivés, faute de run et d’approbation audio correspondante.
- Aucun plan, reçu ou résultat CapCut n’est simulé.

En fin de contenu, garder l’accordéon `Toutes les actions allowlistées · 13` fermé et le message live `Le pont des scripts agents ne répond plus.`. Le conteneur parent est défilant; la capture initiale après montre le contenu jusqu’au début de l’étape 3 sans dock, et jusqu’au début de l’étape 4 avec dock. Le bas reste accessible par défilement dans les deux états.

## Adaptation au dock

| État | Largeur de travail observée | Disposition capturée après |
|---|---:|---|
| Dock droit masqué | Environ 1 205 px après la bibliothèque | Projet pleine largeur; quatre cartes séquentielles; repère sur une ligne. Les cartes occupent la largeur disponible. |
| Dock droit affiché | Environ 421 px | Même ordre et mêmes libellés, une seule colonne. Le repère et les contrôles s’enroulent; le document défile verticalement. Aucun panneau ne passe sous le dock. |

La largeur et le bouton de visibilité du dock restent ceux du shell partagé. Les captures natives et leurs SHA-256 sont dans [le manifeste post-build](post-build-capture-manifest.json); elles couvrent egui, pas les pixels WebView2/CEF.

## Revue post-implémentation

- La compilation du bundle Desktop a réussi; des avertissements Rust sont restés dans plusieurs modules du dépôt.
- Les captures [sans dock](after-live-no-right-panel.png) et [avec dock](after-live-right-panel.png) montrent le même module, projet, draft et fenêtre après build.
- Le repère utilise uniquement les gardes existantes et reste non-interactif; les treize actions restent dans leur accordéon.
- Le panneau, la colonne étroite et l’absence de débordement horizontal sont visibles; les cartes inférieures sont accessibles par défilement.
- Aucun test automatisé n’a été exécuté et aucun mouvement d’interface n’est proposé.
