# Skill Montage Vidéo : Jump Cut dynamique & Resserrement

## Intention artistique
Le jump cut dynamique resserre le flux de parole en retirant les respirations excessives, hésitations et silences improductifs. Il confère à la narration un rythme moderne, direct et percutant, typique des formats courts et vidéos explicatives à fort engagement.

## Méthode de découpage et de raccord
1. **Détection du silence (seuil usuel -30 dB à -35 dB) :** Isoler les plages de silence supérieures à 250 ms entre deux prises de parole.
2. **Marge de respiration (garde temporelle) :** Préserver impérativement une marge de sécurité de 4 à 8 frames avant le premier son et de 2 à 4 frames après le dernier son pour éviter tout son tronqué ou claquement audio.
3. **Ripple edit atomique :** Rapprocher les segments coupés en mode ripple sur la piste active sans désynchroniser les autres pistes verrouillées ni perturber les clips musicaux.
4. **Micro-fondu audio (crossfade 2 à 5 frames) :** Appliquer une transition audio imperceptible sur chaque raccord pour garantir l'absence de pop ou de clic acoustique.

## Règles de mise en œuvre pour l'agent
- **Préservation des pistes verrouillées :** Ne jamais déplacer un clip situé sur une piste verrouillée.
- **Alternatives A/B :**
  - **Partition A (Resserrement énergique) :** Coupe franche avec respiration minimale (4 frames de garde), rythme très tonique.
  - **Partition B (Respiration naturelle) :** Coupe modérée conservant les pauses de réflexion expressives (8 à 12 frames), rythme plus posé.
- **Vérification :** Contrôler la timeline à la cadence native du projet (60 i/s) pour vérifier l'intelligibilité des liaisons verbales.
