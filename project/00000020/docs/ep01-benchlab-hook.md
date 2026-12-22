# EP01 BenchLab — Hook Duo 0–19 s (bench_duel)

Architecture : `bench_duel` (archétype `product_review_comparison`). Locuteur 1 = Analyste (chiffres, preuves), Locuteur 2 = Pragmatique (usage réel, coût). Chiffres : pages officielles lues le 2026-12-21, nature « affiché » pour les trois prix.

## Texte Duo (4 répliques, 35 mots parlés)

Locuteur 1: Dix mille unités par mois. Zapier affiche cent vingt-neuf dollars, Make seize, n8n cinquante euros.
Locuteur 2: Seize : Make gagne ?
Locuteur 1: Non : seize dollars de crédits, cent vingt-neuf de tâches, cinquante d'exécutions.
Locuteur 2: Vérifions ce que chaque chiffre compte.

Mesures `editing-studio audio voice plan` (mode `duo`, provider `gemini`, `gemini-3.8-flash-tts`) : voir `native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-SCRIPT-REPORT.md`. Le plan compte aussi les préfixes `Locuteur N:` dans `charCount` (estimation = caractères ÷ 15,5), d'où la sobriété du texte.

## Première image (0,0 → 1,5 s)

Fond sombre `clean_studio`. Un seul élément lisible : le chiffre **10 000** en grand, avec la date `21.12.2026` en petit dessous. Aucun logo, aucune capture brute. Le premier mot est prononcé à 0,0 s, en même temps que l'apparition du chiffre.

## Séquence visuelle (0 → ~19 s)

| Temps (indicatif) | Visuel | Son |
|---|---|---|
| 0,0–1,5 s | « 10 000 » + date, plein cadre | Locuteur 1 : « Dix mille unités par mois. » |
| 1,5–6,5 s | trois cartes affichées (Zapier 129 $, Make 16 $, n8n 50 €) en face-à-face, étiquette « affiché » | Locuteur 1 : les trois prix |
| 6,5–8,5 s | bascule sur la carte Make, mise en avant | Locuteur 2 : « Seize : Make gagne ? » |
| 8,5–15,5 s | la carte Make se retourne sur « crédits », puis tâches (Zapier), exécutions (n8n) | Locuteur 1 : les trois unités |
| 15,5–19 s | les trois unités côte à côte, chiffre en surbrillance | Locuteur 2 : « Vérifions ce que chaque chiffre compte. » |

Aucun plan statique au-delà de 3,5 s (règle de la chaîne).

## Garde-fous

- Le hookSeed du sujet (« un outil coûte 190 EUR et l'autre 0 à 20 EUR ») est contredit par les pages officielles : il n'est pas repris.
- Pas de promesse « dix fois moins cher » (ratio non démontré).
- Aucun lien affilié (`adsense_only`).
