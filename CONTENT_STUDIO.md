# Studio de transformation de contenu

## Objectif

Le Studio transforme une référence éditoriale en plan de production original :
brief, angle, script de travail, storyboard vertical, liste d’assets et
contrôles avant export.

Il ne sert pas à télécharger puis republier automatiquement une vidéo tierce.
Une référence publique permet d’étudier un sujet ou une structure ; le résultat
doit être composé d’assets détenus, sous licence compatible ou dans le domaine
public.

## Parcours MVP

```text
Référence YouTube
  -> Métadonnées publiques
  -> Statut des droits
  -> Angle original
  -> Script et storyboard
  -> Checklist assets / faits / audio
  -> Relecture humaine
  -> Montage local et export
```

L’interface est accessible dans l’onglet **Studio** de Track / Content.

Les plans générés sont enregistrés dans une bibliothèque privée isolée par
utilisateur. Ils peuvent être rouverts après un rafraîchissement, puis
réexportés en Markdown ou en manifeste JSON. D1 est utilisé lorsqu’il est
disponible ; le repli mémoire permet de tester le parcours local sans service
payant.

## Statuts des droits

- **Je possède les droits** : fichiers appartenant au projet ou produits par
  l’équipe.
- **Licence vérifiée** : licence ou autorisation conservée dans la note du
  projet.
- **Domaine public** : vérifier que le fichier et sa version précise sont bien
  dans le domaine public.
- **Autorisation en attente** et **Droits inconnus** : le plan est généré pour
  préparer la recherche, mais la production est bloquée.

## Architecture

- `app/domain/studio.ts` : contrats du brief, des scènes et des contrôles.
- `app/server/studio-service.ts` : lecture publique YouTube et génération
  déterministe du plan, sans API payante.
- `app/api/studio/plan/route.ts` : route authentifiée du Studio.
- `app/api/studio/projects/route.ts` : liste privée des projets sauvegardés.
- `app/api/studio/projects/[projectId]/route.ts` : recharge un plan précis.
- `app/server/studio-project-service.ts` : persistance D1 ou mémoire et séparation par utilisateur.
- `app/features/studio/api-client.ts` : client navigateur.
- `app/components/creator-studio.tsx` : interface du pipeline.

## Production locale à 0 €

Après validation humaine, le montage peut utiliser les outils recensés dans
`OUTILS_VIDEO_OPEN_SOURCE.md` : Kdenlive, FFmpeg, Audacity, whisper.cpp,
Subtitle Edit, GIMP et ImageMagick. Le Studio prépare le travail, mais ne
publie pas automatiquement sur TikTok ou YouTube.

## Exécuter un pack localement

Depuis un manifeste JSON exporté par le Studio :

```bash
npm run studio:prepare -- --manifest "C:\\chemin\\projet.json" --output "C:\\chemin\\production"
```

Cette commande crée les dossiers `00_rights` à `07_export`, le brief, le
script, le storyboard CSV, la checklist d’assets et le journal de droits. Elle
retourne le code 2 si le projet est préparé mais bloqué parce que les droits ne
sont pas confirmés.

Pour produire un premier MP4 vertical avec des assets locaux autorisés :

```bash
npm run studio:render -- --manifest "C:\\chemin\\projet.json" --image "C:\\chemin\\fond.png" --audio "C:\\chemin\\voix.wav" --output "C:\\chemin\\sortie.mp4"
```

Le rendu utilise une image, une narration et éventuellement un fichier SRT.
Le projet utilise le binaire local `ffmpeg-static` quand il est disponible,
avec `ffmpeg` présent dans le PATH comme solution de repli. Il exige un
manifeste avec un statut `owned`, `licensed` ou `public-domain` et une note de
preuve. Il ne prend pas la vidéo de référence comme entrée et ne
publie rien en ligne.

## Règles produit

1. Ne jamais considérer « trouvé sur Internet » comme une preuve de licence.
2. Ne pas supprimer de filigrane, logo ou attribution pour faire passer un
   contenu tiers pour le nôtre.
3. Ne pas reprendre le script, la voix, la musique ou le montage d’une source.
4. Vérifier les chiffres, noms, citations et promesses avant narration.
5. Conserver la preuve d’autorisation de chaque asset.
6. Faire une relecture humaine avant tout export ou partage public.
