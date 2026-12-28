# Maquettes Chat Multi-Abonnements V1 (`integrated-chat-v1`)

- **Date :** 2026-12-28
- **Viewports cibles :** `1360×860` CSS (fenêtre nominale Windows `100 %` / `125 %` DPI) et `980×680` CSS (mode compact sans voile bloquant).
- **Mode de surface :** `Operate` (neutre NLE, 100 % `tokens.css` Clair & Sombre, gouttière externe symétrique `12 px`).
- **Fichiers visuels :**
  - `chat-v1-1360x860-dark.png` (Thème Sombre Studio)
  - `chat-v1-1360x860-light.png` (Thème Clair)

## Contrats UX verrouillés (alignés Cloud + Contre-Audit Local)
1. **Colonne droite sans `.wp-overlay-scrim` :** sous `1500 px`, `Inspecteur ⇄ Copilote` partagent la colonne droite (`<= 400 px`) afin que le Lecteur, la Timeline et le Glisser-Déposer restent 100 % accessibles.
2. **Sélecteur unifié de modèles (`ChatModelPicker.svelte`) :** 1 seul clic affiche `★ Favoris` en tête puis tous les modèles des abonnements **Claude Code**, **Codex CLI** et **Antigravity (`agy.exe`)** réunis, avec le réglage **Effort** intégré.
3. **Composer robuste sans `contenteditable` :** `<textarea>` natif avec insertion de jetons `[@clip:id]` au curseur + bandeau de puces synchronisé (`×` bidirectionnel) + pilule d'ancrage Studio live + file d'attente 1 message + brouillons persistés par fil.
4. **2 modes explicites :** `Conseil` (lecture seule stricte + coupe-circuit Rust `TC_CHAT_ACCESS_MODE=readonly`) et `Studio` (actions réversibles reliées à `StudioAgentDiffBar`).
