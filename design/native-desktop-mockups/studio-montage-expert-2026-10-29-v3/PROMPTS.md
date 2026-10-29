# Prompts ImageGen — Montage V3

Mode : outil intégré `image_gen`, aucune API/CLI.

## Première direction

```text
Use case: ui-mockup
Asset type: high fidelity desktop video editor design proposal, Track Content, French, wide 1920x1032 approximately.
Input images: image 1 CapCut is ONLY reference for visual density, restrained charcoal surfaces and editor hierarchy. Image 2 Track Content is the product/content reference: preserve native top 78px Windows menu and app tab shell, real French controls, portrait sponge-on-glass footage and split clips. Do not copy CapCut branding, effects catalog or functions.
Primary request: Recompose the Track Content montage section professionally, grounded in the product, rather than three equally wide empty cards. Make one coherent compact toolbar directly below the existing top shell: project title “Expérience avec une bouteille Mirinda” at left; existing view tabs “Montage vidéo”, “Frame sélectionnée”, “Timeline”, “Texte & audio”; composition selector “Montage des rushs”; “Enregistrer”, “Enregistré”; view visibility icon; “Importer des médias”, “Bibliothèque”, turquoise “Exporter la timeline”. All are one 50px row at this wide size, balanced, no overlaps. Active Montage vidéo uses thin turquoise underline. No duplicate project/title/selector.
Below: 3 connected flat charcoal editor panes, small gutters, no nested large rounded cards. Left media pane about 420px wide: top “Séquences” and active “Médias” tabs; section “MÉDIAS DE LA COMPOSITION” with small “＋ Importer” menu; exactly ONE real media row containing portrait thumbnail, filename “snaptik_7688080020069240086_v3.mp4”, secondary “VIDÉO · 155.367 s”. No invented sources. Keep clean empty lower area. Center wide flexible viewer: “APERÇU DU MONTAGE” and “576 × 1024”, subtle “Agrandir” and “Partager cet instant”; portrait sponge/glass frame from reference centered large, image height approximately 375px. Transport below image with play, stop, seek and “00:10.800 / 00:20.000”. Right inspector about360px wide: “INSPECTEUR”; “Partager cette sélection”; full source filename wrapped at most two lines; tidy aligned fields “Position timeline” value “8.96667 s”, “Entrée source” value “8.96667 s”, “Durée” value “11.03333 s”; quiet disabled “Appliquer les bornes”. Do not invent transform, color, AI or audio controls.
Bottom full width timeline roughly 420px high begins around y600. Native-style compact toolbar preserving plus, “＋ Piste”, pointer, undo/redo, scissors, delete, ripple delete, previous/next frame, “10.800 s”, microphone, magnet, link, zoom, fit, “Sélection de passages”. Ruler 00:00 to00:20, playhead10.8sec. Four visible lanes Piste1–Piste4 reflecting the supplied project, two contiguous video segments on Piste1 split at8.96667sec, second outlined turquoise; other lanes empty. Filmstrip thumbnails show sponge/glass and dark readable title strip. Lane controls left compact and aligned.
Style: precise flat desktop UI, Segoe/Inter-like readable French typography, base #141414, panes #262626, borders #404040, text #E0E5E5, muted #9C9C9C, accent #00C1CD. Low radii4px. Clear spatial hierarchy, no shadows, no gradients, no marketing treatment.
Constraints: exact French labels, no search box, no filters, no effects/transitions browser, no fake tabs or controls, no render error banner (messages belong to global context popover), no fake data, no floating promotional elements. Produce one crisp full-window screenshot mockup, not a comparison board.
```

## Affinage ciblé

```text
Use case: ui-mockup. Refine the supplied Track Content UI mockup. Keep all real French labels, window shell, project, sponge-glass portrait, source file and single compact top toolbar. Correct the composition rather than restyling it.
Target approximately1920x1032. Left library width420px, right Inspector width360px, flexible central viewer gets all remaining width. Flat #262626 surfaces with4px radii, NO gradients, NO shadows. Move timeline top upward to approximately59% of full window height; increase timeline working height. Preserve portrait image aspect9:16, use maximum available panel height.
Critical source fidelity corrections: show ONLY “Piste 1” because current composition source prunes empty tracks; remove Piste2/3/4. Keep two clips on Piste1 split precisely at8.96667 seconds. Ruler linear0–20 seconds. White playhead at10.800 seconds, exactly54% of timeline ruler width, not at9.5seconds. Inspector duration EXACTLY “11.03333 s” (five decimal places), source in and timeline position EXACTLY “8.96667 s”. Use proper magnet/snap symbol, chain/link symbol and two distinct delete commands (delete gap, ripple delete). No eye symbol for view visibility: use small checklist/list icon matching source. Keep main tabs Montage vidéo / Frame sélectionnée / Timeline / Texte & audio and exact action buttons.
No error/status card because this is the normal saved, no-render-status design state. No invented media, filters, search, AI, transform or color controls.
Retain the good readable grouping, modest typography, clearer selected clip title strip. Produce one complete crisp screenshot, not a board.
```

