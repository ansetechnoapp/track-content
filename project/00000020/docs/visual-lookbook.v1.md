# Lookbook visuel — BenchLab EP01 (Hook 0–30 s)

> Source d'étude : 3 vidéos de référence réelles de la chaîne `ch_c79df4bc63454c628e44a7ad84c3f297` (**BenchLab — Comparatifs Logiciels & Outils IA**) sélectionnées via `creators references top3 --count 3 --window-days 90`.  
> Planche d'inspection : `medias/00000020/qa/ref-lookbook-3videos.png` (frames stockées dans `medias/00000020/qa/ref_study/`, **jamais importées dans le montage final**).

## 1. Les 3 vidéos analysées

| Pôle | Créateur | Titre | ID YouTube | Vues | Outlier | Score |
|---|---|---|---|---:|---:|---:|
| `local_leaders` | AlegrIA \| L'IA pour les non-techs | *Harvard vient de découvrir que l'IA ne marche pas vraiment* | `-yrp8KElQh4` | 53 255 | 14,00× | 81,96 |
| `us_vanguard` | Tina Huang | *Local AI In 19 Minutes* | `evmxl4KGqbY` | 275 835 | 7,57× | 80,97 |
| `rising_challengers` | Lukas Margerie | *GPT-6.3 Astra vs Claude Fable 5.2: I Built a Game, a Site, and a Commercial* | `KBvXCKVskD0` | 13 098 | 10,23× | 80,02 |

### Observations clés frame par frame

1. **AlegrIA (`-yrp8KElQh4`)** :
   - **Preuve documentaire plein cadre** (F3 à 20 s, F5 à 322 s) : affiche de vrais extraits de sources officielles (étude Harvard, presse) sur fond contrasté avec **cartel source propre en bas à droite** (`Source : Chen et Stratton, Harvard, 19 novembre 2025`).
   - **Callout mot-clé ultra-court** (F2 à 10 s) : pastille sombre à coins arrondis (`BEAUCOUP PLUS`) — lisibilité immédiate sans surcharge.
2. **Tina Huang (`evmxl4KGqbY`)** :
   - **Hook immédiat sur vraie interface** (F1 à 3 s) : ouvre directement sur un logiciel réel en mode sombre avec mise en évidence accent (curseur / zone active), avant toute explication longue.
   - **Énergie visuelle et contraste** (F2 à 10 s) : rupture chromatique / lumière franche pour relancer l'attention autour de 10 s.
3. **Lukas Margerie (`KBvXCKVskD0`)** :
   - **Palette sombre nuancée avec profondeur** (F1 à 3 s, F2 à 10 s) : jamais un gris plat ; fond bleu-ardoise profond (`#0B1120` → `#0F172A`), halo radial accent, grille fine quasi invisible.
   - **Visualisation de données intégrée** (F2 à 10 s) : courbe / graphique translucide avec chiffres clés surdimensionnés (`18.6%`, `17.4%`) et question pilote en pilule haute.
   - **Mise en scène produit / navigateur** (F5 à 180 s) : vraie interface capturée dans une fenêtre arrondie sombre posée sur le plateau avec ombre douce et léger contour lumineux.

---

## 2. Règles visuelles concrètes retenues pour EP01 BenchLab

### A. Palette sombre nuancée (zéro gris plat)
- **Fond principal** : dégradé radial profond `#0F172A` (centre haut) vers `#070B14` (bords), texture **grille technique subtile** (`rgba(148, 163, 184, 0.06)`, pas 48 px) + **vignette douce**.
- **Halos d'accent contrôlés** :
  - Accent BenchLab (vert émeraude) : `#22C55E` (halo 14–18 % opacité).
  - **Zapier** : `#FF4A00` (orange officiel).
  - **Make** : `#6D28D9` → `#A855F7` (violet officiel).
  - **n8n** : `#EA4B71` (corail-rose officiel).
- **Surfaces de cartes** : verre sombre dépoli `rgba(15, 23, 42, 0.82)` avec bordure fine `1px solid rgba(148, 163, 184, 0.16)` et ombre portée profonde (`0 24px 64px rgba(0, 0, 0, 0.55)`).

### B. Hiérarchie typographique à 3 niveaux
1. **Niveau 1 — Chiffre / Titre héros** : `Segoe UI` / `Inter` ExtraBold (800), 96–148 px (`10 000`, `129 $`, `16 $`, `50 €`), `tabular-nums`, letter-spacing serré `-0.03em`, blanc pur `#F8FAFC`.
2. **Niveau 2 — Unité / Étiquette métier** : SemiBold (600–700), 22–32 px, majuscules espacées (`+0.08em`), couleur marque ou `#94A3B8`.
3. **Niveau 3 — Cartel source / Preuve / Date** : Medium (500), 16–18 px, `rgba(203, 213, 225, 0.78)`, aligné bas-droit ou pied de carte (`Pages officielles lues le 21.12.2026`).

### C. Grille Bento asymétrique
- **Zéro alignement plat de boîtes filaires identiques** : quand une carte est citée (ex. Make à `6,5–10,0 s`), elle passe en **vedette agrandie** avec halo violet et contraste plein, tandis que les autres passent en retrait (`opacity: 0.32`, léger flou/échelle réduite).
- Comparatif des 3 prix (`1,8–6,5 s`) : 3 cartes Bento de largeurs équilibrées + **barres proportionnelles horizontales/verticales** montrant visuellement l'écart `129 $` vs `50 €` vs `16 $`.

### D. Mise en scène des vraies captures d'interface
- Captures HD 1920×1080 officielles (`zapier.com/pricing`, `make.com/en/pricing`, `n8n.io/pricing`) intégrées dans des **cadres navigateur arrondis** (`border-radius: 18px`) avec barre de titre sobre (URL affichée), légère perspective/rotation contrôlée, **zoom progressif continu** (`scale` 1.0 → 1.06) et **cartel date** visible.

### E. Schémas de mécanisme
- Le passage clé (`16,8–24,5 s`) remplace le texte abstrait par un **vrai diagramme de workflow à 5 nœuds** (Trigger → Filtre → IA → CRM → Slack) montrant concrètement que :
  - **n8n** : `×1 exécution` (tout le workflow)
  - **Zapier** : `5 tâches` (1 par étape exécutée)
  - **Make** : `5 crédits` (1 par opération)
- Aucune collision : séparation nette entre le diagramme haut/centre et la ligne d'équivalence basse.

### F. Discipline sous-titres & zone de sécurité
- Bande basse dédiée (`bottom: 44–96 px`), fond sombre discret semi-opaque (`rgba(7, 11, 20, 0.80)`), texte net blanc `#F8FAFC`, aucune carte ni cartel ne descend sous `y = 930 px` (marge de sécurité de 150 px en bas).
- Zéro mot orphelin (corriger `euros.`), zéro tiret parasite (`- Et moi`), max 2 lignes courtes synchronisées à la voix.

### G. Palette SFX tactile (discrète sous Kore & Fenrir)
- `sfx:hit_editorial` : ouverture `0,00 s` (« 10 000 »).
- `sfx:pop_badge` / `sfx:click_ui` : allumage de chaque carte prix et nœud du schéma.
- `sfx:whoosh_soft` : bascules d'idée (grille prix → zoom Make → unités → workflow → pages officielles).
- `sfx:chime_insight` : révélation clé (« pas du tout la même chose »).
- `sfx:camera_shutter` : apparition des 3 vraies captures tarifaires officielles.
- Lit d'ambiance très léger sous la voix (`duck` automatique pour garantir une intelligibilité maximale de Kore & Fenrir).

---

## Lookbook v2 — Références 100 % Faceless 30 fps

> Références 100 % faceless animées visées pour les comparatifs Tech/SaaS BenchLab (lot `QG3` / `EP01-BENCHLAB-HOOK30-30FPS-SPEC.md`) :
> - **ByteByteGo** (`https://www.youtube.com/watch?v=-7M4JuxdWwc`) — schémas système animés nœud par nœud, flèches tracées, compteurs en direct.
> - **Fireship** (`https://www.youtube.com/watch?v=bS9R6aCVEzw`) — rythme serré, typographie forte, relances visuelles rapides sans temps mort.
> - **CodeHead** (`https://www.youtube.com/watch?v=_Wf0NikMyAA`) — esthétique sombre soignée, transitions fluides, mise en scène claire d'interfaces réelles.

### Règles de production 30 fps (zéro diaporama PNG fixe)
1. **Mouvement interne continu (30 fps)** : chaque scène du Hook est un **vrai clip vidéo MP4** (`1920×1080`, `30 fps`, H.264 `yuv420p`) animé par **`gsap-3.14.2` local** (`native/track-content-desktop/resources/motion-runtimes/gsap-3.14.2/gsap.min.js`), capturé frame par frame en mode déterministe (`tl.seek(t)`) et encodé via FFmpeg.
2. **Zéro frame gelée > 1,5 s** : les compteurs roulent (`0 → 10 000`, `1 → 5`), les barres proportionnelles poussent en temps réel, les flèches SVG se tracent via `stroke-dashoffset` (Trim Path), les nœuds s'allument séquentiellement au mot exact de la voix.
3. **Fond profond & cohérent** : `#090D16` avec grille de points subtile animée lentement + halos radiaux doux aux couleurs de marque (`Zapier #FF4F00`, `Make #7C3AED`, `n8n #EA4B71`).
4. **Captures UI réelles** : vraies captures HD (`zapier.com/pricing`, `n8n.io/pricing`) animées avec zoom virtuel et surligneur jaune ; pour `make.com/en/pricing` (bloqué par Cloudflare sans session humaine CEF), aucune fausse page n'est simulée — mention `provide_asset` transparente et datée `21.12.2026`.
5. **Ordre Z & Audio** : piste `Légendes Auto` strictement à l'**index `0`** de `comp.tracks` ; SFX tactiles réellement audibles (`gain` `0,45`–`0,65`) + léger tapis ambiant CC0 sous la voix.
