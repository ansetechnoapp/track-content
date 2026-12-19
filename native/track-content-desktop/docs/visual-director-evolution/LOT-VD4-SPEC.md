# LOT-VD4-SPEC — 6 Kits Paramétriques Multi-Domaines (HyperFrames/Motion), Badges UI v2 & Passe Unique de Vérification Globale (VD1 → VD4)

**Vague :** 4 / 4 (**Code-Only pendant l'implémentation → PUIS 1 SEULE PASSE DE VÉRIFICATION GLOBALE**)
**Plan parent :** `native/track-content-desktop/docs/visual-director-evolution/MASTER-PLAN.md`
**Rapport consolidé obligatoire :** `native/track-content-desktop/docs/visual-director-evolution/LOT-VD1234-REPORT.md`

---

## 1. Objectif
1. Combler d'un coup les **6 grands trous de templates paramétriques** révélés par le Registre Vivant (36 formats), en couvrant **tous les domaines vidéo** (Presse/Docu, Data/Finance/Sport, Bento/Specs Produits/Reviews, Carte/Voyage/Logistique, UI/Chat/Lower-Third Actu/Code, Classements Top-10/BD/Fiction) avec 6 nouveaux `template-manifests` JSON 100 % conformes à `template-manifest.v1.schema.json`.
2. Afficher discrètement (zéro formulaire, 100 % `tokens.css`) le **`domainArchetype`** et la **`styleVariation`** dans `PlannerNicheForgeView.svelte` et `PlannerChannelPlanView.svelte` (tous deux largement sous 45 Ko).
3. Mettre à jour `parity_contract_tests.rs` et exécuter **la passe unique de validation finale** (Rule 8).

---

## 2. Inventaire Exact des Fichiers (Vague 4)

### Nouveaux fichiers à créer (6 templates JSON conformes `template-manifest.v1.schema.json`)
Inspecter d'abord 1 template existant (`resources/editing-studio/template-manifests/neural-metric-explainer.v1.json` ou `title-card.v1.json`) pour respecter **au champ près** la grammaire `template-manifest.v1.schema.json` et les tests existants de `template_manifest.rs` :
1. `native/track-content-desktop/resources/editing-studio/template-manifests/press-clipping-highlight.v1.json` *(Coupure de presse / source web + surlignage animé — Docu, Actu, Science, Business)*
2. `native/track-content-desktop/resources/editing-studio/template-manifests/data-chart-reveal.v1.json` *(Graphique barres/courbe + compteur KPI — Finance, Tech, Sport, Business, Éducation)*
3. `native/track-content-desktop/resources/editing-studio/template-manifests/bento-spec-scorecard.v1.json` *(Grille Bento / Fiche comparative Specs & Verdict — Tests Produits, Comparatifs, SaaS, Cours)*
4. `native/track-content-desktop/resources/editing-studio/template-manifests/map-route-callout.v1.json` *(Carte & Trajet pointillé + pins — Voyage, Géopolitique, Histoire, Logistique)*
5. `native/track-content-desktop/resources/editing-studio/template-manifests/ui-social-chat-mockup.v1.json` *(Carte Post / Chat / Email / Lower-Third Broadcast — Actu, Commentaire, Storytelling, Tech)*
6. `native/track-content-desktop/resources/editing-studio/template-manifests/ranking-comic-panel-flow.v1.json` *(Podium Top-10 / Tier-List & Cases BD/Storyboard — Divertissement, Gaming, Fiction, Culture Pop)*

### Fichiers existants à modifier (chirurgical)
1. `native/track-content-desktop/src/editing_studio/template_manifest.rs` *(si les manifests built-in sont listés en `include_str!`, y enregistrer les 6 nouveaux manifests et ajuster les compteurs de tests si applicables)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter `domainArchetype?: string`, `styleVariations?: StyleVariation[]` sur les types NicheForge, `styleVariationId?: string` sur `ChannelPlanItem`, `visualFormatId?: string` sur `VideoPatternRecord` — vérifier que `types.ts` reste `< 45 Ko` !)*
3. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` *(badge lecture seule `Domaine : ...` + liste compacte des déclinaisons `styleVariations` si présentes ; zéro `<form>`, 100 % `tokens.css`, taille finale `< 45 Ko`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerChannelPlanView.svelte` *(badge discret de la déclinaison de style assignée sur chaque carte sujet si `styleVariationId` non vide ; zéro `<form>`, 100 % `tokens.css`, taille finale `< 45 Ko`)*
5. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `src/editing_studio/visual_formats.rs`, `src/agent_cli/editing_studio/visual_formats.rs`, `src/agent_registry/catalog_cli_visual_formats.rs` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## 3. Passe Unique de Validation Finale (Règle 8 — Strictement en Fin de VD4)

Exécuter dans cet ordre exact **une seule fois** après avoir terminé le code des Vagues VD1, VD2, VD3 et VD4 :

1. **Pré-contrôle rapide (correction groupée) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests`
   *(Si une erreur de type/compilation apparaît, tout corriger d'un coup puis relancer uniquement ce pré-contrôle jusqu'au 0 erreur.)*
2. **Porte de Maintenance Unifiée UNIQUE (6/6 PASS obligatoire) :**
   - `powershell -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`
   *(Couvre Hygiene + Modularity Budget Rust <=200Ko / UI v2 <=45Ko + Cargo Check + Cargo Clippy `-D warnings` + Cargo Test complet + `pnpm check & build`.)*
3. **Build Debug Final + 5 Smoke Tests CLI :**
   - `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
   - `track-content-desktop --compact editing-studio visual-formats list` *(vérifier `count == 36`, 8 domaines couverts)*
   - `track-content-desktop --compact editing-studio visual-formats recommend --intent compare_evaluate --domain product_review_comparison` *(vérifier Top 3 pertinent produit/comparatif)*
   - `track-content-desktop --compact editing-studio visual-formats recommend --intent entertain_gamify --domain entertainment_quiz_ranking` *(vérifier Top 3 pertinent quiz/classement)*
   - `track-content-desktop --compact editing-studio skills show visual_research visual_production_director` *(vérifier 36ᵉ skill complet)*
   - `track-content-desktop --compact agent search "visual formats recommend" --limit 5` *(vérifier EXIT CODE 0)*
4. **Rédaction du Rapport Consolidé :**
   - Écrire `native/track-content-desktop/docs/visual-director-evolution/LOT-VD1234-REPORT.md` avec : résultats exacts 6/6 de `Invoke-MaintenanceGate.ps1`, tailles exactes des fichiers modifiés/créés, sorties des 5 smoke tests CLI et confirmation de zéro violation des fichiers protégés.
