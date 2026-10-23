# Prompts de la maquette

Le flux a utilisé l’outil ImageGen intégré. Les deux captures live archivées ont servi de référence de structure et d’état. Les sorties brutes restent conservées; `render-review.mjs` compose les maquettes finales sur le shell live et corrige le seul libellé d’aide déformé.

## Après large — génération et correction

### Prompt initial

```text
Use case: ui-mockup
Asset type: high-fidelity redesign proposal for the Track Content native Windows desktop app, shown as a 1280×820 screenshot.
Input image: the live current screen with the right dock hidden; use it as the exact app-shell, typography, palette, project-context, and existing-controls reference. This is a proposed new layout, not a screenshot of implemented code.
Primary request: visibly reorganize the current “Audio · Audacity” workspace from its current 2×2 card grid into a single vertical 4-step pipeline. Preserve the native Windows title bar, app toolbar, left icon rail, current project and exact projectId/draftId, and current light cream/green Track Content visual style. Keep the right dock hidden.
Layout: keep the app chrome, then the existing page header. Put the active project context in one compact full-width strip below the header, including the existing “Choisir le projet Desktop…” button. Below it, show a four-step static guide in this exact order: “1 · Projet Audacity et piste”, “2 · Surveillance et prises”, “3 · Écoute et décisions”, “4 · Ajouter à CapCut”. Then put the four matching workflow sections in the same top-to-bottom order in four full-width horizontal bands, never in a 2×2 grid. Align existing controls clearly; wrap only as needed.
Exact interface text to retain: the captured title and subtitles; the exact project/draft IDs; “Choisir le projet Desktop…”, “Choisir un fichier .aup3…”, “Contrôler Audacity”, “Relire la liaison”, “Lire les pistes et l’empreinte”, “Précontrôler le lien”, “Actualiser l’état et les prises”, “Démarrer la surveillance…”, “Arrêter la surveillance…”, “Enregistrer ces décisions…”, “Précontrôler l’ajout CapCut”, “Ajouter à la fin de la timeline…”; adapter “3.7.x” with “4.x” available; “Choisir une variante prête…”; the exact no-variant warning, audio approval checkbox, disabled transcription checkbox, collapsed “Toutes les actions allowlistées · 13”, and current red runtime error.
State fidelity: no .aup3 file, link, watcher status, run, or ready variant is selected. Audio approval is unchecked, transcription approval is disabled, and CapCut run actions are disabled. Do not invent results, audio, waveforms, or controls.
Composition: crisp native application screenshot, existing light palette, no dark-theme change, no marketing gloss, no new navigation or buttons beyond the static guide. Ensure exact French spelling and no duplicate controls.
```

La première sortie avait aussi ajouté `Charger les sorties du run` dans la carte de surveillance sans run sélectionné. Ce contrôle a été retiré avant de garder la version large.

### Correction conservée

```text
Use case: precise-object-edit
Input image: the proposed after mockup. Change only one unsupported item: remove the button labeled “Charger les sorties du run” from step 2. In the live state shown, no run is selected, so that action is not present in this screen state. Preserve every other label, state, position and visual detail. Do not add or duplicate any other control.
```

## Après avec dock ouvert — génération étroite et correction

```text
Use case: precise-object-edit
Input image: the actual live baseline screenshot with the right dock open. Preserve the app chrome, left icon rail and right Flow dock. Change only the content area between x=76 and x=495 below the toolbar.
Replace the current clipped 2×2 Audacity card grid with the same readable single vertical pipeline designed for the available approximately 420 px work column. Put the compact active-project context first, then the non-interactive four-step guide and the four full-width cards in order. Wrap controls vertically; permit vertical scrolling. Do not let module content extend behind the dock.
Retain the exact live project, projectId, draftId, title, subtitles, control labels and enabled/disabled states. No .aup3 file, watcher result, run, ready variant, waveform or media is present. Keep the blank CEF viewport neutral. Step 4 continues below the fold; no accordion control is introduced.
```

ImageGen had changed the `.aup3` helper to `Le fichier est déplacé ni renommé.` The compositor replaces that sentence with the exact source string `Le fichier ne sera ni déplacé ni renommé.` before producing the delivered image.

La demande de correction de géométrie et de rendu du dock a été la suivante :

```text
Use case: precise-object-edit
Input image: the actual live baseline screenshot with the right dock open. Preserve the entire top app chrome, left icon rail and right Flow dock exactly as pictured, including the right dock boundary at x=496. Edit only the content area between x=76 and x=495, below the toolbar.
Replace the current clipped 2×2 Audacity card grid with a readable single vertical pipeline, specifically designed for the available approximately 420 px work column. Keep all cards single-column and full-width, wrap controls vertically where needed, and allow the page to scroll below the viewport. Do not let module content extend behind or under the right dock.
Retain the current light cream/sage palette, project title “Une minute pour commencer”, exact projectId “projet-3f424433-6d23-4ac7-8b78-56d34be295d7”, exact draftId “94D1C057-99FA-46FE-BF50-E5D052FBC705”, exact page title/subtitles, and exact controls/states from the live capture and current code. Keep a small static four-step guide and the exact no-variant warning. No new controls; no “Charger les sorties du run”. No fabricated Audacity file, watcher result, run, variant, waveform or media.
```
