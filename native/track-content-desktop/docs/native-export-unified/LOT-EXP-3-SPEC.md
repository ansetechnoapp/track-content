# LOT-EXP-3-SPEC — Transport Binaire `OnPaint` BGRA Sans PNG (Accélération 3× `Class C` & `LiveScene`), Priorité `h264_qsv` & Cache Disque de Spans SHA-256

- **Plan parent :** `docs/native-export-unified/MASTER-PLAN.md`
- **Dépendance :** `LOT-EXP-1-SPEC.md` et `LOT-EXP-2-SPEC.md` implémentés.
- **Mode d'exécution :** **100 % Code-Only** (ne lancer aucun `pnpm` ni `cargo` à la fin de ce lot ; enchaîner directement sur `LOT-EXP-4-SPEC.md`).

---

## 1. Élimination du Goulot PNG Base64 — Flux Binaire Brut `BGRA` OSR → FFmpeg

1. **Extension propre du protocole `CanvasRenderer` (`browser-runtime/src/protocol.rs`, `browser-runtime/src/host.rs`, `src/editing_studio/native_export/osr_pipe.rs`) :**
   - Exposer une commande de capture binaire frame-exacte du tampon `OnPaint` BGRA (`width × height × 4` octets) vers un fichier/tube binaire ou mémoire partagée locale (sans encodage PNG ni encodage base64 JSON).
   - Dans `src/editing_studio/native_export/osr_pipe.rs` (< 18 Ko) :
     - Alimenter directement `ffmpeg -f rawvideo -pix_fmt bgra -s <w>x<h> -r <fps_num>/<fps_den> -i pipe:0` encodé par l'encodeur sélectionné par `encoder_probe.rs` (`h264_qsv` High Profile en priorité, `-threads 0`, métadonnées `bt709` / `tv`).
     - Appliquer le même flux binaire RLE pour les overlays `Class B` (écriture directe du buffer RGBA brut avec réplication des frames statiques en mémoire, zéro compression PNG intermédiaire).
     - Conserver un repli propre hors-CEF (Edge `--guest` en mode CLI headless pur) avec transport brut ou capture rapide si aucune instance `browser-runtime` OSR n'est active.

---

## 2. Priorité Matérielle `h264_qsv` & Zéro Bridage sur `LiveScene` et `fast_preview.rs`

1. **`resources/motion-runtimes/studio-motion-craft-render.mjs` (`detectH264Codec`, l. 78) :**
   - Remplacer la boucle `['libopenh264', 'h264_mf', 'libx264']` par une vraie micro-sonde `64×64` testant dans l'ordre :
     **`['h264_qsv', 'h264_mf', 'libx264', 'libopenh264']`**
     avec `-threads 0` et métadonnées `bt709` / `tv` / `yuv420p` uniformes (accélération massive de la cuisson `LiveScene` et compatibilité stream-copy directe en `Class A` lors de l'export final !).
   - Supprimer tout bridage `-threads 1` ou `-threads 2` éventuel dans le pipeline.
2. **`src/editing_studio/fast_preview.rs` (`detect_h264_codec`, l. 94) :**
   - Remplacer l'inspection textuelle naïve par l'appel direct à `crate::editing_studio::native_export::encoder_probe::probe_best_h264_encoder(&ffmpeg_exe)` (vrai test `64×64` + priorité `h264_qsv` + `-threads 0`).

---

## 3. Cache Disque de Spans Adressé par SHA-256 (`span_cache.rs`) & Hygiène Artefacts

1. Créer `src/editing_studio/native_export/span_cache.rs` (< 14 Ko) :
   - Stocke chaque segment vidéo pur (`Class A`, `Class B`, `Class C`) sous `<composition_root>/.cache/spans/<sha256>.mp4` (avec verrou atomique `.lock`, écriture temporaire `.partial.mp4` renommée à la fin, et reçu JSON `<sha256>.receipt.json`).
   - La clé SHA-256 inclut : version du moteur `NativeUnified`, profil encodeur H.264 actif, signature canonique du span (`width`, `height`, `fps`, clips, transforms, LUT, overlays RLE), et `(taille, mtime_ns)` ou `sha256` de tous les médias référencés par ce span.
   - Lors d'un ré-export après une retouche locale (ex. modification d'un `TextClip` ou d'une `LiveScene` de 5 s sur une vidéo de 20 min), seuls les 1 à 2 spans invalidés sont recalculés ; tous les autres sont réutilisés en **0 ms** via `concat -c:v copy` (objectif mesuré `< 35 s`).
2. **Intégration dans `src/editing_studio/code_artifacts_scanner.rs` :**
   - Référencer `.cache/spans/` dans le scanner d'artefacts afin que les spans référencés par la composition active soient protégés et que les spans orphelins puissent être purgés proprement par la politique de rétention existante.
3. Ajouter des tests unitaires dans `span_cache.rs` (déterminisme SHA-256, invalidation ciblée d'un seul span sur modification d'un clip, nettoyage de `.partial.mp4` après annulation).
