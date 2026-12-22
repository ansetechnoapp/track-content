# EP01 BenchLab — n8n vs Make vs Zapier : sources tarifaires vérifiées (étape 01)

Date de vérification : 2026-12-21
Projet : `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` · Item : `cpi_eaf3f35672c741d5b6988cabddb38f93` (P95, approved)
Méthode : lecture des pages officielles (fetch direct). Les agrégats tiers ne servent qu'à repérer les écarts, jamais de chiffre affiché à l'écran.

## 1. Sources primaires lues

| Outil | Page officielle | Constat |
|---|---|---|
| n8n | https://n8n.io/pricing | Page en EUR, affichage « facturé annuellement » par défaut. Aucune date de mise à jour visible (footer « © 2026 »). |
| Make | https://www.make.com/en/pricing | Page en USD. Unité facturée = **credits** (les « operations » n'apparaissent que dans la FAQ et un lien d'aide). |
| Zapier | https://zapier.com/pricing (version machine-readable `pricing.md`, `last_updated_at` 2026-12-21) | Page en USD, tarifs par palier de tâches. |

## 2. Chiffres pour 10 000 unités / mois (à reprendre à l'écran, datés)

| Outil | Plan couvrant 10 000 | Prix affiché | Facturation | Dépassement |
|---|---|---|---|---|
| n8n | **Pro** — 10K workflow executions | **50 €/mois** | annuelle (mensuelle non visible sur la page lue) | « Capped » dans le tableau (pas de tarif unitaire affiché) |
| Make | **Pro** — 10 000 credits (calcul, voir ci-dessous) | **16 $/mois** : **affiché** sur la carte Pro (Core 9 $, Teams 29 $) | mode de facturation **non confirmé** sur la page lue ; badge « Save 15% » affiché | Achat de crédits supplémentaires en lots de 1 000 ou 10 000 à prix fixe (prix non visible) |

**Make, nature des chiffres (distinction obligatoire) :**
- **Affiché** : plan Pro à 16 $/mois ; tarif Pro à **1,60 $ par 1 000 crédits** (« $1.60 /1,000 credits »).
- **Affiché** : curseur « 10,000 credits/mo » (valeur de curseur, pas un plan nommé).
- **Calculé** : 10 000 crédits × 1,60 $ / 1 000 = **16 $/mois**. Ce total n'est écrit nulle part sur la page ; il est cohérent avec la carte Pro, mais c'est un calcul.
- **Non affiché** : le prix de vente des crédits supplémentaires.
| Zapier | **Pro** — 10 000 tâches (ou Team, même palier) | **129 $/mois** Pro annuel / **193,50 $/mois** Pro mensuel ; Team 169 $ annuel / 253,50 $ mensuel | annuelle = -33 % | Annuel : 1,25× le tarif de base ; mensuel : 2,5× ; plafond PPT à 3× l'abonnement |

Lecture à l'écran : le coût se joue sur la **facturation** et le **dépassement** autant que sur le prix d'appel. Make consomme 1 credit par action de module ; Zapier compte les tâches (1 tâche par action réussie) ; n8n compte les exécutions de workflow (pas les étapes).

## 3. Points de désaccord à signaler (ne pas trancher à l'écran)

- **n8n Starter / Pro, mensuel :** les agrégats tiers citent 24 € et 60 € ; la page officielle lue n'affiche que le prix annuel (20 € / 50 €). Le chiffre mensuel n'est donc **pas** publiable sans recheck.
- **Zapier Professional, plan de base :** une page blog indique 750 tâches à 19,99 $ ; la page officielle affiche 750 comme premier palier mais sans prix de plan visible hors palier. Le 10 000 se lit sur le tableau par palier.
- **Make :** les estimations tierces donnent 10 000 opérations à 10 $ à 19 $ ; l'unité actuelle est le **credit**, donc tout visuel doit écrire « crédits », pas « opérations ».

## 4. Verdict pour le sujet (chiffré, daté, sourcé)

- Scénario de référence : **10 000 unités / mois** sur un même workflow de 5 étapes.
- Lecture à montrer à l'écran (prix annuels, à dater) : **n8n Pro 50 €** · **Make Pro 16 $** · **Zapier Pro 129 $** pour le même palier de 10 000 (la comparaison d'unités n'est pas identique : n8n compte les exécutions, Zapier les tâches, Make les crédits — à expliquer à l'oral).
- Le titre initial promettait « 10x moins cher ». **Ce ratio n'est pas démontré par ces pages** : l'écart entre Make (16 $) et Zapier Pro annuel (129 $) est d'environ 8x sur les plans affichés, mais il dépend de la règle de comptage de chaque outil. **Décision (2026-12-21) : titre réécrit sans « 10x »**, « n8n vs Make vs Zapier : le coût réel à 10 000 unités ». Le ratio ne revient qu'après un test réel.
- Limite à citer (règle de chaîne) : chaque outil a au moins un défaut concret. n8n : pas de tarif d'exécution publié pour les plafonds ; Make : les crédits sont consommés par les routeurs et outils (≠ 0) ; Zapier : dépassement à 2,5× en mensuel.

## 5. Garde-fous

- Aucune capture ni copie de fiche produit ; tarifs figurés **datés 2026-12-21** et renvoyés à la source officielle.
- Aucun lien affilié (mode `adsense_only`).
