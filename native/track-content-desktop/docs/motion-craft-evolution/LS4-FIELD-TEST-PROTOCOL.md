# Protocole de Test Terrain — Validation LS3.1 / LS4 sur le Pilote `00000020` (BenchLab EP01)

- **Date :** 2026-12-24
- **Prérequis :** `LS4-A`, `LS4-A.1`, `LS4-B` et `LS4-C` compilés dans `target/debug/track-content-desktop.exe` ; « Montage principal » du projet `00000020` restauré (rév. 188, 7/7 clips, 7/7 recettes embarquées).
- **Durée totale estimée :** 5 à 8 minutes à l'écran.

---

## Préparation (30 s)
1. Ouvrir **Track Content Desktop** sur le projet `00000020` (*BenchLab EP01*).
2. Si le bandeau **« Agent Timeline »** s'affiche : cliquer impérativement sur **« Tout garder »** *(ne jamais cliquer « Tout annuler »)*.
3. **Dupliquer « Montage principal »** en une chronologie jetable `Test Terrain LS4` afin de faire les essais sans salir ton hook validé.

---

## Les 6 Vérifications Terrain (sur `Test Terrain LS4`)

| # | Scénario testé | Action exacte | Critère de réussite vérifiable |
| :--- | :--- | :--- | :--- |
| **1** | **Fidélité visuelle LiveScene (`LS4-A`)** | Double-cliquer sur **P03** (`clean_typo_punch`, `6,4 → 10,3 s`) pour ouvrir l'atelier `◈ Scène`. Régler l'opacité d'une ligne à `0,9` et lire 2 s ; tester un fondu d'entrée (`fade`) ; déplacer un élément de `10 px`. | L'opacité reste stable à `0,9` (ne chute plus vers `0`), le fondu apparaît nettement, aucun saut de position, et la ligne 1 (*« 16 $ chez Make… »*) + ligne 2 (*« Match déjà plié ? »*) sont intactes. |
| **2** | **`custom_html` + GSAP (`LS4-A`)** | Ajouter ou modifier un bloc `custom_html` annoté `data-tc-id` + `data-tc-start="0.2"` + `gsap.from(..., { y: 36, opacity: 0 })` et scrubber entre `0,1 s`, `0,4 s` et `1,2 s`. | Masqué avant `0,2 s`, glisse et apparaît progressivement de `0,2 s` à `0,8 s`, puis stable à `1,0` (même après un aller-retour temporel). |
| **3** | **Annulation `Ctrl+Z` & Coupe `Split` (`LS4-B`)** | Faire une retouche de position/texte sur P03 puis appuyer sur **`Ctrl+Z`**. Ensuite couper (`Split`) un clip LiveScene (ex. P02) au milieu et inspecter les deux moitiés. | `Ctrl+Z` annule proprement la retouche (la recette vit dans `Composition`). Les deux moitiés coupées restent chacune éditables en LiveScene et la seconde moitié joue la deuxième partie de l'animation (pas le début). |
| **4** | **Export UI asynchrone & Annulation (`LS4-C`)** | Modifier une ligne sur P03 (pour la rendre *dirty*), puis cliquer sur **Exporter**. Observer la barre d'avancement pendant la cuisson LiveScene, tester **Annuler** une fois, puis relancer jusqu'au bout. | Retour UI immédiat (zéro gel / zéro « Délai dépassé »), progression affichée `Cuisson LiveScene 1/1…` → FFmpeg, annulation propre, puis MP4 final identique à l'aperçu WebView2. |
| **5** | **Export Agent fidèle (`LS4-C`)** | Demander à l'agent local de retoucher un texte sur `Test Terrain LS4` et de lancer un export agent (ou sous-rendu de zone). | L'export lancé par l'agent cuit automatiquement la scène modifiée et produit le nouveau texte dans le MP4 (plus d'ancien MP4 figé). |
| **6** | **Vraie Planche Contact (`LS4-C`)** | Générer une planche contact `0–30 s` sur `Test Terrain LS4` (`editing-studio preview capture --contact-sheet 6 --start-sec 0 --end-sec 30`). | Les 6 vignettes affichent les **vraies images décodées** des clips LiveScene (`placeholderVideoFrameCount == 0`, zéro bandeau `VIDEO: nom`). |

---

## Clôture du Test
- Supprimer la chronologie jetable `Test Terrain LS4` une fois les 6 cases au vert.
- Revenir sur **« Montage principal »** (rév. 188 intacte) et lancer la suite du montage d'EP01 (`0:30 → 9:18`, 8 min 48 s restantes).
