# Voix Google Gemini 3.8 TTS (Free Tier 0 €)

Moteur natif intégré dans **Studio → Audio → Voix** et en CLI (`track-content-desktop editing-studio audio voice ...`).

## Modèles autorisés (0 € / Free Tier AI Studio)
- `gemini-3.8-flash-tts` (défaut narration & expressivité)
- `gemini-3.8-flash-lite-tts` (auditions rapides & économie de quota)

## Fonctionnalités
- **Voice Design & Remix** (`POST /v1beta/voices`, `prompted` / `remixed`)
- **Bibliothèque 2 000+ voix** (`GET /v1beta/voices`, cache SQLite 24h)
- **30 voix studio intégrées** (`Kore`, `Leda`, `Zephyr`, `Charon`, `Puck`, etc.)
- **Mode Quota-Safe** : découpage en macro-blocs (`1 800` car.), pacing `4 500 ms`, reprise bloc par bloc sur HTTP 429, normalisation `-14.0 LUFS`.
