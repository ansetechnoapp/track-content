# Provenance des polices Inter — révision v6

## Source et licence

- Distribution source : `@fontsource/inter@5.2.8`, sous-ensemble Latin, trois fichiers WOFF2 statiques.
- Licence : SIL Open Font License 1.1. Le texte fourni avec les fichiers source est conservé dans [OFL.txt](./OFL.txt) (SHA-256 `3b0a5fca3d17942cde889069889dedbbbd075e9b599968c82a95f4d944e9b345`).
- Les fichiers source restent dans `work/p14-motion/fonts/`, emplacement ignoré par Git. Ils ne sont pas présents comme fichiers WOFF2 autonomes dans le dossier projet.

## Octets utilisés par la composition

`composition-v6.mjs` incorpore les octets WOFF2 en base64 dans `FONTS_B64` et les charge par `FontFace` depuis des URL `data:font/woff2`. Les empreintes des octets décodés ont été comparées aux fichiers source locaux le 2026-11-02 :

| Graisse | Fichier source | Octets | SHA-256 |
|---:|---|---:|---|
| 200 | `inter-latin-200-normal.woff2` | 23 920 | `a95c398b0d5b3d0521ac0a0436469bb0483603dde6c620e37e3005f7d967fbd0` |
| 500 | `inter-latin-500-normal.woff2` | 24 272 | `f3779f1efccc4bdcdf9c0a02ab95bf6bd092ed09c48c08cedc725889edd1d19f` |
| 800 | `inter-latin-800-normal.woff2` | 24 400 | `a7d0a50f15d389cad679238466bdb5fc9787aa0715719064ce25abaff042820d` |

Chaque empreinte intégrée correspond exactement au WOFF2 source de même graisse. Aucun nouveau fichier WOFF2 n’a été copié dans le projet.

## Gate avant commit

La décision consignée dans [plan.md](../../plan.md) exige une approbation explicite avant tout commit contenant les données binaires des polices. Comme ces octets sont embarqués dans le source JavaScript plutôt que stockés dans des fichiers WOFF2 séparés, l’approbation applicable à ce payload n’est pas documentée ici : le gate reste ouvert. Cette note établit la provenance et la licence; elle ne vaut pas approbation.
