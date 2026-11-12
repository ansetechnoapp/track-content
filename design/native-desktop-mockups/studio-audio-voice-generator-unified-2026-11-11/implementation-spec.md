# Spécification — fenêtre commune de génération de voix

## Tâche et hiérarchie

Depuis **Audio → Sources**, ouvrir **+ Générer une voix**, choisir Edge TTS ou Google Gemini, réaliser l’essai, l’écouter et le valider, générer la narration complète, l’écouter et la valider, puis l’insérer dans la timeline. En cas d’échec, le message et les champs restent associés au moteur qui a produit l’état.

Le titre **Générer une voix** et les deux choix de moteur occupent l’en-tête. Le corps ne montre que le formulaire du moteur actif. Le pied conserve les actions du formulaire actif. Un état **En cours** ou **Prêt** peut apparaître dans le choix de moteur sans remplacer les messages détaillés du formulaire.

## Contrôles et comportement

| Contrôle | Rôle et contrat |
|---|---|
| **+ Générer une voix** | Ouvre la fenêtre commune avec le dernier moteur utilisé; Edge TTS est le choix initial. |
| **Edge TTS** | Affiche le formulaire Edge avec sa langue, sa recherche/voix, ses profils et réglages, son extrait d’essai, ses validations et son import existants. |
| **Google Gemini** | Affiche le formulaire Gemini avec son texte, ses 30 voix, ses deux modèles, sa consigne de style, son avis d’envoi à Google, son écoute et ses validations existants. |
| **× / Fermer / Échap** | Ferme la fenêtre commune et arrête l’aperçu local. Edge TTS garde aussi sa fermeture par clic extérieur; Gemini conserve son comportement antérieur et ne se ferme pas ainsi. Fermer pendant une requête ne prétend pas l’annuler; son état reste propre à son moteur. |
| **Insérer dans la timeline** | N’agit que lorsque les validations, le contexte projet/composition, le résultat et la piste cible satisfont les gardes existantes du moteur actif. |

Le changement de moteur arrête l’aperçu du moteur quitté; il ne transfère ni brouillon, ni reçu, ni approbation, ni résultat à l’autre moteur. Le changement d’onglet pendant un travail en cours masque le formulaire actif, tandis que le libellé de l’onglet signale l’opération. L’action en cours n’est pas annulée. Les deux parcours utilisent le gestionnaire commun **Scripts agents** : pendant une génération, l’autre moteur reste consultable mais ses commandes de lancement sont désactivées; le pont refuse aussi un démarrage concurrent demandé par une action externe.

## Structure et tokens

- Un seul overlay et une seule `Area` egui, centrés dans les bornes du Studio et limités par 580 × 730 points avec une marge de 16 points.
- Fond et panneau : jetons existants `BACKDROP`, `PANEL` et `SEPARATOR`; texte `TEXT`; accent `ACCENT`; rayon `RADIUS_PANEL`; police et taille `TEXT_TITLE`.
- En-tête partagé au-dessus d’un contenu moteur scrollable. Les actions de formulaire restent sous le scroll; le contenu garde ses limites de hauteur existantes.
- En fenêtre compacte, réutiliser le même cadre centré et faire replier la ligne d’en-tête selon `horizontal_wrapped`; le formulaire garde son scroll vertical. Aucun changement de taille minimale de fenêtre n’est inclus.
- À 980 × 780 points, garder l’intitulé replié **Réglages vocaux** entièrement visible au haut du formulaire Edge; le reste du formulaire reste défilable et le pied fixe.
- Aucun mouvement décoratif ajouté. Le changement de moteur prend effet au frame suivant; le choix et le focus doivent être revus dans une capture live.

## États à conserver

- Edge : vide, précontrôle, génération test/narration, aperçu prêt, résultat validé, erreur/reprise et insertion.
- Gemini : texte/options éditables, génération du test, test prêt et écouté, test approuvé, génération de narration, narration prête et approuvée, insertion, erreurs et masquage pendant l’attente.
- Fermeture/réouverture : conserver textes, options, résultats et validations tant que le projet/composition reste valide. Ne pas confondre le statut prêt d’un moteur avec celui de l’autre.
- La clé Gemini reste absente de l’interface; son avis de confidentialité demeure dans le formulaire Gemini.

## Revue de fidélité et limites

Les libellés des entrées source visibles dans la capture utilisateur sont présents au même endroit dans le code antérieur. Les deux propositions montrent ces entrées fusionnées et les libellés d’en-tête ajoutés. Les formulaires correspondent aux contrats courants; les valeurs dessinées sont des états de démonstration et ne prouvent ni chargement ni sélection ni disponibilité d’une clé.

La capture fournie ne nomme pas son build; ses pixels n’établissent pas la taille logique egui. Quatre snapshots du build courant ont été obtenus avec `gui-diagnostics` en fixture synthétique, en 1920 × 1080 et 980 × 780 points, pour les deux moteurs. Ils confirment le contenu rendu, l’accès au pied et le défilement compact; ils ne proviennent pas de la fenêtre utilisateur. Le focus, les clics, la fermeture clavier/extérieur, la poursuite d’une génération masquée et une synthèse/import interactifs restent à qualifier dans une fenêtre utilisateur.
