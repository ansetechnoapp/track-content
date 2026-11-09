# Spécification de refonte — « Visuels du script » (Établi Studio NLE & États vides)

**Date :** 7 novembre 2026  
**Auteur :** Antigravity  
**Validation utilisateur :** Style Établi Studio NLE (3 colonnes + Timeline dédiée en bas) et nouvel écran d'accueil avec gestion exhaustive des cas sans élément.

---

## 1. Vue d'ensemble de l'architecture retenue

L'écran **Visuels du script** abandonne son découpage vertical défilant et ses sous-onglets exclusifs pour adopter la structure ergonomique standard du Studio de montage Track Content :

```
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ BARRE SUPÉRIEURE UNIFIÉE DU STUDIO : Titre projet · Vues (Visuels du script actif) · Source/Voix · Statut · Enregistrer │
├──────────────────────────────────────┬───────────────────────────────────────────┬───────────────────────────────┤
│ 1 · SCRIPT & PASSAGES                │ 2 · RECHERCHE & APERÇU DU VISUEL CANDIDAT │ 3 · INSPECTEUR & TRANSFERT    │
│                                      │                                           │                               │
│ • Éditeur de texte compact           │ • Barre requête Sites (Pexels / Pixabay)  │ • SYNCHRONISER & TRANSFÉRER   │
│ • Découpage en mots cliquables       │ • Grand canevas d'aperçu 16:9             │   - Bornes temporelles        │
│ • Liste ordonnée des passages        │ • Candidats associés au passage actif     │   - Montage & piste cible     │
│   (statuts : prêt, transféré,        │   (vignettes, métadonnées, formats)       │   - Gros bouton CTA Transfert │
│    à explorer)                       │                                           │ • DÉCISIONS ÉDITORIALES &     │
│                                      │                                           │   DROITS D'USAGE              │
│                                      │                                           │ • Accordéon replié :          │
│                                      │                                           │   Détails techniques (SHA-256)│
├──────────────────────────────────────┴───────────────────────────────────────────┴───────────────────────────────┤
│ TIMELINE DÉDIÉE (BAC À SABLE) — Ancrée en bas, toujours visible                                                  │
│ 1 · Passages  |  2 · Voix repère  |  3 · Visuels retenus  |  4 · À explorer                                      │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Inventaire exhaustif des cas « Sans élément » (Empty States & Missing Data)

Chaque cas d'absence d'élément est désormais traité avec un **message clair, orienté créateur vidéo, et proposant immédiatement l'action suivante** :

| # | Cas de figure | Message affiché à l'utilisateur | Action / Contrôle associé |
|---|---|---|---|
| **1** | **Aucun document créé (Accueil)** | *« Atelier d'illustration du script (B-roll & Visuels) : découpez votre texte en passages, associez-leur des vidéos ou images, puis transférez-les dans votre montage sans jamais dérégler votre timeline principale. »* | 2 cartes : `+ Créer un script de travail` (vert turquoise) ou `Importer une copie figée d'un script existant`. |
| **1b** | *Import de script demandé mais aucun montage n'existe dans le projet* | *« Aucun montage n'est encore disponible dans ce projet. Créez un montage dans l'onglet Montage vidéo, ou commencez directement avec un script de travail libre. »* | Bouton d'import grisé avec explication. Carte « Créer un script de travail » mise en avant. |
| **1c** | *Import demandé mais les montages n'ont pas de texte* | *« Les montages de ce projet ne contiennent pas encore de texte narratif. »* | Redirige vers la création libre ou vers l'onglet Montage vidéo. |
| **2** | **Document créé mais le champ de script est vide** | *« Collez ou saisissez ici votre texte narratif (script, voix off, propos parlés)... »* (dans le champ texte) | Bouton `+ Créer ce passage` désactivé : *« Tapez du texte pour découper vos premiers passages. »* |
| **3** | **Script saisi mais aucun passage créé** | *« Aucun passage créé pour l'instant. Les passages représentent les moments clés de votre narration à illustrer. Cliquez sur les mots ci-dessus pour délimiter une phrase, puis cliquez sur '+ Créer ce passage'. »* | Grille de mots active avec aide visuelle. |
| **4** | **Passage créé mais aucun visuel associé** | *« Ce passage n'a pas encore de visuel associé. Lancez une recherche d'images/vidéos sur Sites (Pexels, Pixabay), ajoutez un fichier depuis votre ordinateur, ou notez une idée de référence. »* | Canevas d'aperçu sobre avec 4 boutons d'action rapide : `[ Préparer recherche d'images ]`, `[ Préparer recherche vidéo ]`, `[ + Choisir fichier local… ]`, `[ + Ajouter idée / réf. ]`. Bouton Transférer désactivé avec texte d'aide. |
| **5** | **Le candidat est une simple Idée ou Référence web** | *« Ce candidat est une idée de référence. Pour pouvoir l'insérer sur les pistes de votre montage, associez-lui un fichier image (JPG, PNG) ou vidéo (MP4) de votre ordinateur. »* | Bouton `[ Associer un fichier local… ]` mis en avant. Bouton Transférer désactivé avec rappel que les idées restent dans l'atelier. |
| **6** | **Fichier média local introuvable ou déplacé** | *« Fichier média introuvable sur le disque à l'emplacement d'origine. »* | Bouton `[ Localiser le fichier sur l'ordinateur… ]` pour rétablir l'aperçu et autoriser le transfert. |
| **7** | **Aucune voix off de référence liée** | *« Timing estimé (aucune voix off liée au montage). Les durées sont calculées au rythme de lecture moyen et restent ajustables à la main. »* | Permet le calage manuel des secondes ou bouton `[ Lier une voix repère ]`. |
| **8** | **La voix off du montage a changé depuis l'import** | *« La voix off du montage source a été modifiée. Vérifiez le calage de vos visuels. »* | Boutons directs : `[ Actualiser les temps depuis la voix ]` ou `[ Détacher la voix repère ]`. |
| **9** | **Toutes les pistes du montage cible sont verrouillées/masquées** | *« Aucune piste disponible dans le montage cible. Déverrouillez ou rendez visible une piste dans l'onglet Montage vidéo pour autoriser le transfert. »* | Bouton Transférer bloqué avec explication de sécurité. |
| **10** | **Collision de placement vidéo sur la même piste** | *« Cette plage horaire chevauche déjà un clip vidéo sur la piste sélectionnée. Choisissez une autre piste (ex. Piste 2) ou décalez l'heure de début. »* | Sélection de piste alternative ou ajustement des bornes temporelles. |

---

## 3. Plan de modification du code Rust

1. **`editing_studio_editor_ui.rs` :**
   - Inclure `EditingStudioView::ScriptVisuals` dans `studio_view_uses_merged_toolbar` pour supprimer le bandeau redondant et l'avertissement de scroll.
   - Supprimer le conteneur `ScrollArea::vertical` racine qui forçait toute la vue à défiler.

2. **`editing_studio_script_visuals_ui.rs` :**
   - Refactoriser `render_first_document_ui` et `render_empty_independent_timeline` pour implémenter l'écran d'accueil héroïque centré (Cas 1).
   - Remplacer le système d'onglets exclusifs (`Script` | `Recherche` | `Timeline dédiée`) par l'Établi 3 colonnes (`render_script_column`, `render_research_and_preview_column`, `render_inspector_and_transfer_column`) avec la `Timeline` ancrée en bas.
   - Intégrer les composants d'état vide décrits ci-dessus dans chaque colonne.
