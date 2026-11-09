# Skill Audio : Normalisation sonore LUFS (EBU R128 / ITU-R BS.1770)

## Intention artistique & fonctionnelle
Ce skill garantit que l'intégralité du mixage audio respecte les normes professionnelles de volume sonore (Loudness) pour la diffusion numérique. Il évite que le spectateur doive monter ou baisser le volume entre les différentes parties de la vidéo ou lors de la transition avec d'autres contenus sur YouTube, TikTok ou les lecteurs de podcast.

## Standards cibles par plateforme
1. **YouTube / Réseaux sociaux vidéo** :
   - Loudness intégré cible : **-14.0 LUFS** (tolérance ± 0.5 LUFS).
   - True Peak maximal : **-1.0 dBTP** (pour prévenir les distorsions lors du ré-encodage AAC/Opus).
   - Loudness Range (LRA) : **< 8 LU** (dynamique resserrée adaptée à l'écoute sur smartphone ou haut-parleurs nomades).
2. **Podcasts / Audio parlé seul** :
   - Loudness intégré cible : **-16.0 LUFS** (stéréo) ou **-19.0 LUFS** (mono).
   - True Peak maximal : **-1.0 dBTP**.
3. **Diffusion Broadcast TV (Europe - EBU R128)** :
   - Loudness intégré cible : **-23.0 LUFS** (True Peak -1.0 dBTP).

## Chaîne de traitement recommandée
1. **Pré-mixage des pistes individuelles** :
   - Voix : calibrée entre -18 LUFS et -16 LUFS individuellement avec compression douce (ratio 2.5:1 à 3.5:1).
   - Musique sous voix : -28 LUFS à -32 LUFS (via ducking).
   - SFX : pics ne dépassant pas -14 dB FS.
2. **Master Bus** :
   - Égaliseur passe-haut coupe-bas (High-pass à 30 Hz).
   - Limiteur transparent / True Peak Limiter avec plafond à -1.0 dBTP.
   - Ajustement du gain final pour caler le niveau intégré exactement sur la cible de la plateforme.
