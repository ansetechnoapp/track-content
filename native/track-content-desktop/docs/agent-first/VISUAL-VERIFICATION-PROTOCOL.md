# Protocole Agent — Vérification Visuelle Obligatoire (`sync-assets` · `preview capture` · `desktop screenshot`)

Date : 2026-12-15  
Portée : Tout agent autonome produisant, retouchant ou auditant un montage vidéo ou l'interface UI v2 de **Track Content Desktop**.

---

## 1. Loi Anti-Aveuglement

Un agent ne doit **jamais** déclarer un montage visuel « prêt pour revue humaine » sur la seule foi de fichiers posés dans `project/<folder>/visuals/`. Seule la **vérité de la Composition SQLite** fait foi.

---

## 2. Boucle Standard après Toute Génération ou Retouche de Médias

1. **Synchroniser la Composition avec les fichiers disque modifiés :**
   - Pour 1 fichier précis :
     ```text
     track-content-desktop editing-studio timeline replace-asset <replace.json>
     ```
   - Pour un lot de fichiers retouchés en place (ex. 87 visuels) :
     ```text
     track-content-desktop editing-studio timeline sync-assets <project-id> <composition-id> --match-by-name --dry-run
     track-content-desktop editing-studio timeline sync-assets <project-id> <composition-id> --match-by-name
     ```
2. **Générer la planche-contact depuis la vraie Composition SQLite (obligatoire avant toute porte humaine ◆) :**
   ```text
   track-content-desktop editing-studio preview capture <project-id> <composition-id> --contact-sheet 6
   ```
3. **Vérifier le diagnostic JSON ET l'image PNG générée :**
   - Contrôler dans la sortie JSON :
     - `missing_asset_count == 0` (aucun média interne manquant ou illisible),
     - `visible_script_text_overlay_frames == 0` lorsque la piste `Script` doit rester masquée (évite tout double texte superposé),
     - chaque frame possède au moins 1 calque visuel actif (`active_visual_clips >= 1`).
   - Ouvrir/inspecter le PNG de la planche-contact pour confirmer l'absence de slides debug, de texte parasite, de photo hors-sujet ou de cadre noir.
4. **Pour un instant précis à inspecter en détail :**
   ```text
   track-content-desktop editing-studio preview capture <project-id> <composition-id> --timecode 155.0 --width 1280
   ```

---

## 3. Audit Visuel de l'Interface du Logiciel (Fenêtre Desktop Ouverte)

Lorsqu'un agent doit diagnostiquer ou vérifier l'interface utilisateur réelle (chevauchement de boutons, panneau vide, thème Clair/Sombre, rendu CEF + WebView2) :

```text
track-content-desktop desktop screenshot --zone full
track-content-desktop desktop screenshot --zone preview
track-content-desktop desktop screenshot --zone timeline
track-content-desktop desktop screenshot --zone work_panel
```

- En mode headless (aucune fenêtre Desktop ouverte), `desktop screenshot` retourne `desktop_not_running` : utiliser `editing-studio preview capture` pour inspecter la vidéo.
