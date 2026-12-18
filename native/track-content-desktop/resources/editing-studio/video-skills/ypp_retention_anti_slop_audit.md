# Auto-audit rétention & anti-slop YPP

1. Capturer la planche contact du Hook `0-30 s` via `editing-studio preview capture --contact-sheet`.
2. Exécuter `editing-studio retention audit` au seuil `max_static_span_sec` de la niche (`<= 4.5 s` par défaut).
3. Exécuter `editing-studio copyright audit` et vérifier :
   - `blocker_count == 0`
   - Licences musique `CC0` ou vérifiées
   - `flags.syntheticDisclosureChecked: true` si voix/vidéo IA détectée
4. Zéro contournement FFmpeg ou Python externe.
