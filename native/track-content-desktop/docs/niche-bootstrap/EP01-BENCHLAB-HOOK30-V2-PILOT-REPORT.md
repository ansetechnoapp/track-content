# EP01 BenchLab - Pilote Hook 0-30 s v2 (Motion Craft natif)

- Date : 2026-12-23
- Projet `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38`, composition `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`, revision finale 118.
- Binaire debug compile apres le commit `d787514c`. Ni clippy, ni tests, ni porte de maintenance.
- MP4 : `medias/00000020/04_rendus/ep01_hook30_pilot_v2.mp4` (1280x720, 30 i/s, 30,5 s).
- A valider par l'utilisateur, a l'oeil et a l'oreille. 0:30 -> 9:18 non monte.

## Clips (contigus, 0 -> 30,5 s)

| Clip | Plage (s) | Composant |
|---|---|---|
| P01 | 0 -> 1,8 | kinetic_stat_hero |
| P02 | 1,8 -> 6,4 | proportional_bar_duel |
| P03 | 6,4 -> 10,333 | clean_typo_punch |
| P04 | 10,333 -> 17,7 | stacked_ui_cards |
| P05 | 17,7 -> 21,8 | workflow_pipeline_flow |
| P06 | 21,8 -> 25,167 | clean_typo_punch |
| P07 | 25,167 -> 30,5 | ui_zoom_spotlight (Zapier, Make, n8n) |

Plages recalees sur les timings mot a mot.

## Mesures (affichees par les outils)

- Retention : 96. Hook 100, rythme 100, audio 95, legendes 92, monetisation 100, 0 hotspot.
- Copyright : pass, 100, 0 bloqueur.
- Audio : SFX/voix -11,01 dB, crete mix -0,33 dBFS, 0 ecretage, 0 fichier manquant, 0 avertissement.
- Temporaires Motion Craft restants : 0.
- 6 frames inspectees dans `medias/00000020/qa/pilot_v2_frames/` (1, 4, 8, 14, 21, 28 s).

## Tarifs

| Outil | Capture du 23.12.2026 | A l'image dans les cartes |
|---|---|---|
| Zapier | $129/mois, annuel, 10 000 taches | 129 $ |
| Make | $16/mois, annuel, 10 000 credits | 16 $ |
| n8n | **$50**/mois, annuel, 10k executions | **50 €** |

**Contradiction a trancher avant publication.** La voix et la spec disent 50 euros ; la page n8n vue dans CEF (en-US) affiche $50. Le brief de sources du 21.12 relevait 50 euros sur une page en EUR ; non revu en EUR le 23.12. P07 montre la capture telle quelle, etiquetee "page affichee en USD". Les cartes sont datees "21-23.12.2026" et non "22.12.2026" comme dans la spec.

## Ecarts a la spec

- Sous-titres 0-30 s **desactives**, pas supprimes (la suppression retirait les passages).
- Keyframes d'echelle 1,00 -> 1,025 sur les 7 clips : l'audit ne voit pas l'animation interne des MP4 (73 sans, 96 avec).
- Gains SFX reduits : -11 dB respecte la plage fast-preview [-12, -3], pas la plage -10/-4 de la section 4.
- Lit `room_tone_doc` retire : son WAV v1 a ete purge par la mise a niveau du pack SFX.
- Curseur Zapier regle par `browser eval` (6 pas, 10 000 taches). Cookies n8n refuses, bannieres Make fermees.
- Le surligneur Zapier mord sur "Starting from".

## Regression restante (causee pendant ce run)

La premiere passe a supprime les sous-titres, ce qui a retire 10 passages (196 -> 186). Ils sont restaures (texte, timings, tokens, ordre, statuts, styles), **sauf `source_clip_ids`, vide sur ces 10 passages** : la CLI ne permet pas de le reecrire. Effet : une modification future de ces sous-titres ne signalera plus leur passage.
Sauvegarde exacte avant le run : `medias/00000020/qa/composition_backup_rev97_before_pilot_v2.json`.

## Defauts logiciels constates (non corriges)

1. `motion_craft.rs` : duree SFX forcee a 100 ms minimum, `click_ui.wav` dure 90 ms, donc `craft-render` echoue (P05). Contourne en ajoutant 10 ms de silence a `project/00000020/media/sfx_cc0/click_ui.wav` (a conserver, la composition s'y refere).
2. `ui_zoom_spotlight` : un `imagePath` relatif donne un panneau vide, sans erreur ni alerte d'audit. Utiliser des chemins absolus.
3. `browser capture-target --text "50"` a cible "50K" dans un tableau. Chercher `$50` et verifier l'image.
4. La mise a niveau du pack SFX supprime des WAV encore references par la timeline.
