# Pilote du gestionnaire de scripts : aperçu overlay de `00000005`

Date : 2026-09-30

## Faits observés

- L’aperçu `video.overlay-preview` a été lancé via `pnpm run agent:scripts` et le gestionnaire `tools/agent-script-manager.mjs`, pour le projet `00000005` (`0925`) avec une limite de 15 secondes.
- Le rendu a réussi du 12:14:53.270Z au 12:15:17.231Z, soit environ 24 secondes. Les journaux indiquent deux scènes, de 0,40 à 7,70 s et de 7,90 à 15,00 s.
- Le bail déclaré était de 4096 Mio, 3 threads CPU et le verrou `heavy-render`. Ce budget sert à l’admission; ce n’est pas une limite matérielle imposée au processus.
- Le fichier `work/pilot-overlay-preview-00000005-20260930.mp4` a été lu par FFprobe : H.264/AAC, 1920 × 1080, 30 i/s, exactement 15 secondes, 14 686 112 octets.
- `pnpm run scripts:doctor` a réussi : 30 scripts agent, 5 alias et 48 commandes pnpm cohérents.
- Le relevé de ressources postérieur au rendu indiquait 15 787 Mio libres, une réserve système de 8192 Mio, un plafond de 4 threads et deux baux actifs appartenant à d’autres tâches. Ce relevé est postérieur au rendu et ne mesure pas son pic RAM.
- Aucun pic RAM du rendu n’a été échantillonné; aucune conclusion sur son pic réel ne peut donc être tirée de ce pilote.
- Aucune timeline CapCut n’a été modifiée. Le projet `00000005` a déjà ses overlays; ne pas répéter l’insertion. Le projet `00000006` ne possède pas de piste vidéo de base et son insertion d’overlay est bloquée par la garde existante.

## Cause / décision

Le pilote a validé le lancement centralisé, le bail de ressources, les journaux persistants et l’inspection technique du fichier. Il n’a pas validé la mémoire réellement consommée ni une écriture dans CapCut.

## Prévention à conserver

- Continuer à lancer les tâches agent par le gestionnaire et l’ordonnanceur partagé, avec une sortie unique dans `work/`.
- Vérifier les propriétés de sortie avec FFprobe et consulter les baux actifs avant de soumettre d’autres rendus lourds.
- Traiter les budgets déclarés comme estimations d’admission et ne pas annoncer de pic mémoire sans échantillonnage du processus.
- Toute opération d’écriture réelle dans CapCut exige le brouillon précis sélectionné par l’utilisateur et les contrôles de projet correspondants.

## Validation

`video.overlay-preview` terminé avec succès; `ffprobe` confirme le format et la durée; `scripts:doctor` réussit. Aucun test de pic RAM n’a été réalisé.
