# Sélecteur global de projet — numéros et recherche

**État :** implémenté dans le shell natif et vérifié en direct pour la liste et la recherche par numéro.

Le menu global affiche le numéro de dossier à côté de chaque titre et propose une recherche par numéro ou titre. Le composant est partagé par les barres globales de **Studio de montage**, **Navigateur** et **Outils web**. La [fiche d’implémentation](implementation-spec.md) distingue les maquettes pré-code, les captures du binaire et les limites de validation.

## Captures

- [Avant — sélecteur ouvert, 1920 × 1032](baseline-live-open-2026-10-27.png)
- [Maquette — liste et numéros visibles](proposal-open-2026-10-27.png)
- [Maquette — recherche de `00000013`](proposal-search-00000013-2026-10-27.png)
- [Après — liste ouverte, 1280 × 820](post-build-live-open-1280x820.png)
- [Après — résultat de `00000013`, 1280 × 820](post-build-live-search-00000013-1280x820.png)

Les deux propositions sont composées de façon déterministe à partir de la capture native fermée. Seul le rectangle du menu est remplacé. La tentative de génération d’image a redessiné le fond du Studio et a été écartée; elle reste conservée sous `rejected/`.

Régénérer les propositions depuis PowerShell avec :

```powershell
.\render-mockups.ps1
```
