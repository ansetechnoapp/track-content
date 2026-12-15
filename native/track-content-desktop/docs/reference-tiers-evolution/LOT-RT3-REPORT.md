# LOT-RT3-REPORT — Jalon Git RT1+RT2 & Re-calibration Tri-Pôles des 3 Niches

Date : 2026-12-15  
Spécification : [LOT-RT3-SPEC.md](LOT-RT3-SPEC.md)

---

## 1. Jalon Git RT1 + RT2 (Étape 0)

- **Commit sur `main`** : `51e00e27` (`feat(reference-tiers): implement Tri-Tier references backend, CLI/RPC/SSOT parity and UI v2 board (Lots RT1-RT2)`).
- **Code source modifié pendant RT3** : `0` fichier (CLI uniquement via `native/track-content-desktop/target/debug/track-content-desktop.exe`).
- **Dossier temporaire `$env:TEMP\tc-rt3-recalibration\`** : supprimé (`Test-Path == False`).

---

## 2. Tableau Comparatif Final des 3 Niches

| Niche | `channelId` | `local_leaders` | `us_vanguard` | `rising_challengers` | `fresh` / `slow` / `stale` | `readyForTriTierSynthesis` | Style | `defaultWorldId` |
|---|---|---|---|---|---|---|---|---|
| **#1 Business & Tech** | `ch_0f59776a24104fa592f449b650392ae9` | `3` (2 fresh, 1 slow) | `6` (3 fresh, 3 slow) | `4` (3 fresh, 1 slow) | `8` / `5` / `0` | **`true`** | `v3` (`6` sources) | `noir_investigation` |
| **#2 Cyber-Enquêtes** | `ch_497012770e2e45868cc1f3b02a1e0512` | `3` (1 fresh, 2 slow) | `7` (6 fresh, 1 slow) | `3` (2 fresh, 1 slow) | `9` / `4` / `0` | **`true`** | `v2` (`6` sources) | `tech_neon` |
| **#3 Ingénierie & Mégaprojets** | `ch_6d076c7ed7b44a35be4dfcd688b26542` | `5` (2 fresh, 3 slow) | `4` (2 fresh, 2 slow) | `3` (1 fresh, 2 slow) | `5` / `7` / `0` | **`true`** | `v2` (`6` sources) | `doc_old_paper` |

---

## 3. Détail par Niche (Retraits & Re-calibrations)

1. **Niche #1 — Business & Tech (`ch_0f59776a24104fa592f449b650392ae9`)** :
   - **Retirés (`stale` / `404`)** : `@XavierDelmas` (404), *L'Économie Expliquée* (`stale`, 233,3 j), *MagnatesMedia* (`stale`, 459,1 j), *PolyMatter* (`stale`, 143,9 j).
   - **Ajoutés / conservés** : `local_leaders` (*Heu?reka*, *Underscore_*, *Finary*), `us_vanguard` (*The Wall Street Journal*, *CNBC*, *Economics Explained*, *ColdFusion*, *Wendover Productions*, *How Money Works*), `rising_challengers` (*Asianometry*, *Logically Answered*, *fern*, *Modern MBA*).
   - **Style `v3` & `sync-dna`** : 6 `sourceCreators` répartis sur les 3 pôles (2 `local_leaders`, 2 `us_vanguard`, 2 `rising_challengers`).

2. **Niche #2 — Cyber-Enquêtes (`ch_497012770e2e45868cc1f3b02a1e0512`)** :
   - **Retirés (`stale` / erreur)** : `@IT-Connect` (erreur décodage), *Barely Sociable* (`stale`, 179,0 j), *Eric Murphy* (`stale`, 912,9 j), *Processus Thief* (`stale`, 73,1 j).
   - **Ajoutés / conservés** : `local_leaders` (*Micode*, *Underscore_*, *Cookie connecté*), `us_vanguard` (*Fireship*, *Mental Outlaw*, *Computerphile*, *Jack Rhysider*, *NetworkChuck*, *John Hammond*, *David Bombal*), `rising_challengers` (*Low Level*, *LaurieWired*, *Techlore*).
   - **Style `v2` & `sync-dna`** : 6 `sourceCreators` répartis sur les 3 pôles.

3. **Niche #3 — Ingénierie & Mégaprojets (`ch_6d076c7ed7b44a35be4dfcd688b26542`)** :
   - **Retirés (`stale`)** : *Mega Builds* (`stale`, 1482,7 j), *Mustard* (`stale`, 52,7 j), *Tomorrow Build* (`stale`, 4375,9 j).
   - **Ajoutés / conservés** : `local_leaders` (*Monsieur Bidouille*, *Le Réveilleur*, *ScienceEtonnante*, *Xavier Tytelman*, *Scilabus*), `us_vanguard` (*Real Engineering*, *Practical Engineering*, *RealLifeLore*, *Veritasium*), `rising_challengers` (*Branch Education*, *Just Have a Think*, *Real Science*).
   - **Style `v2` & `sync-dna`** : 6 `sourceCreators` répartis sur les 3 pôles.

---

## 4. Contrôle Final & Projets Pilotes

- **Chaîne active restaurée** : `ch_0f59776a24104fa592f449b650392ae9` (*Business & Tech — Enquêtes & Stratégies*).
- **Projets pilotes intacts** : `projet-495c77b5-9bb0-400f-a755-23a2c328536b` (`waiting_human`, `15/18` étapes), `projet-e791b6da-d0f4-4677-b8a7-f424e6417768` (`00000018`), `projet-e05858f6-d400-4223-a048-acde7c298b17` (`00000019`) non altérés.
