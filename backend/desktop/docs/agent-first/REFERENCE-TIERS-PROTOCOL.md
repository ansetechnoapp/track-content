# Protocole Agent — Veille & Forge Tri-Pôles (`local_leaders` · `us_vanguard` · `rising_challengers`)

Date : 2026-12-15  
Portée : Agents autonomes (y compris petits modèles) pilotant **Hub Créateurs (`creators`)**, **Forge de Niche (`niche-forge`)** et **Plan Éditorial de Chaîne (`channel-plan`)** via `track-content-desktop.exe`.

---

## 1. Principe Directeur : 3 Pôles = 3 Compétences Distinctes

Ne jamais traiter toutes les chaînes de référence de la même façon :

1. **`local_leaders` (Marché Cible, ex. FR) — Calibrage langue & packaging local :**
   - Extraire : registre de langue, niveau de vulgarisation, rythme vocal naturel, formulations de titres et concepts de miniatures qui cliquent dans la langue de la chaîne.
   - Ne jamais s'appuyer sur une chaîne `stale` (`> 45 j` sans vidéo longue).
2. **`us_vanguard` (Avant-Garde US, cadence cible `<= 7 j`) — Barre technique & rétention :**
   - Extraire : structure de hook (15–20 s), intervalles de coupe, techniques de motion/2.5D, transitions, relances de rétention et angles à haut RPM.
   - Privilégier les chaînes `fresh` (`<= 7 j`). Les chaînes `slow` (8–21 j, documentaires lourds) restent utilisables pour la qualité visuelle mais doivent être équilibrées par des références hebdomadaires actives.
3. **`rising_challengers` (En Croissance) — Preuve de traction sans notoriété :**
   - Extraire : sujets, promesses et formats qui déclenchent des pics de vues récents (`< 90 j`) sur des chaînes encore modestes (`growthVelocityScore >= 1,5×` vues/abonnés).
   - C'est la **source prioritaire d'idées pour `channel-plan`**.

---

## 2. Boucle 1 — Hygiène des Références & Forge de Niche (Démarrage + 1× / mois)

Exécuter dans cet ordre strict :

1. **Synchroniser les flux et recalculer cadences/fraîcheur/vélocité :**
   ```text
   track-content-desktop creators sync
   ```
2. **Auditer la santé Tri-Pôles de la niche active :**
   ```text
   track-content-desktop creators health
   ```
   Lire `tierCoverage`, `staleCreators`, `slowUsVanguardCreators` et `recommendations`.
3. **Corriger les déséquilibres avant toute synthèse de style :**
   - **Chaîne mal classée :** reclasser sans perdre son historique ni ses patterns :
     ```text
     track-content-desktop creators update <creator-id> <update.json>
     ```
   - **Chaîne `stale` (dormante) :** ne pas la garder dans le style actif ; la remplacer par une chaîne active du même pôle.
   - **Pôle incomplet (`local_leaders < 3`, `us_vanguard < 5` ou `rising_challengers < 3`) :**
     - Si la clé YouTube Data v3 est configurée, chasser des candidats ciblés :
       ```text
       track-content-desktop creators discover "<requête niche>" --tier rising_challengers --lang en --max-subs 150000 --published-within-days 90
       track-content-desktop creators discover "<requête niche>" --tier us_vanguard --lang en --published-within-days 30
       track-content-desktop creators discover "<requête niche>" --tier local_leaders --lang fr --published-within-days 45
       ```
     - Importer par lot dans le bon pôle (`referenceTier`, `marketLang`, `cadenceTargetDays`, `syncAfter: true`) :
       ```text
       track-content-desktop niche-forge channels import-batch <batch.json>
       ```
4. **Produire le pack d'étude frais (fenêtre 180 jours, dormants exclus) :**
   ```text
   track-content-desktop niche-forge study-pack --max-videos-per-creator 8 --window-days 180
   ```
   - Vérifier `tierCoverage.readyForTriTierSynthesis` et `staleCreatorsExcluded`.
   - Les vidéos de plus de 180 jours portant un Pattern Technique horodaté (`radar_video_patterns`) restent automatiquement conservées.
5. **Forger le style & recompiler les 7 skills :**
   - Combiner dans `sourceCreators` au moins **1 créateur de chaque pôle actif** avec des `adoptedStrengths` strictement distinctes (anti-clone).
   - Enchaîner `niche-forge style save` → `niche-forge skills upsert` → `niche-forge template compile` → `niche-forge sync-dna`.

---

## 3. Boucle 2 — Idéation Hebdomadaire pour le Plan Chaîne (`channel-plan`)

1. **Scanner ce qui perce maintenant en Pôle 3 (Croissance) et Pôle 2 (US actif) :**
   ```text
   track-content-desktop creators videos list --tab outliers --tier rising_challengers --published-within-days 90 --limit 25
   track-content-desktop creators videos list --tab outliers --tier us_vanguard --published-within-days 90 --limit 25
   ```
2. **Vérifier la non-saturation et le cadrage local en Pôle 1 (Marché Cible FR) :**
   ```text
   track-content-desktop creators videos list --tab followed --tier local_leaders --published-within-days 180 --limit 30
   ```
3. **Transformer les 2 à 3 meilleurs signaux en sujets originaux :**
   - Choisir un sujet validé en Croissance/US mais encore peu ou mal traité dans le Marché Cible FR.
   - Rédiger un angle original, un `hookSeed` calibré FR, une idée de miniature `<= 3–4 mots` et un `projectSkillSeed` (sources primaires + contraintes visuelles).
   - Injecter directement dans le Plan Chaîne :
     ```text
     track-content-desktop channel-plan items upsert <item.json>
     ```

---

## 4. Garde-fous Invariants

- **Zéro surcharge du Plan Projet :** ne jamais injecter le `study-pack` complet dans un `project_skill` ou dans une étape `active-planner`. Le Colis `active-planner next` doit rester strictement `<= 6 000` octets.
- **Zéro clone :** ne jamais reproduire le titre mot pour mot, la miniature ni la structure exacte d'un seul créateur source.
- **Respect du verrouillage PIN :** si le compte est verrouillé (`account_locked`), stopper proprement et signaler le blocage sans contourner l'authentification.
