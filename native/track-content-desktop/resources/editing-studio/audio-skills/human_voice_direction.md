# Direction de voix humaine

## Écrire pour l'oreille

Vise environ **150 mots par minute** comme repère de rédaction, pas comme mesure de lecture garantie. Lis les phrases à voix haute : une idée principale par phrase, des noms propres faciles à articuler, des nombres écrits dans leur forme parlée lorsque nécessaire. Les phrases de plus de 32 mots méritent une coupe ou une respiration. Utilise `oralAudit` dans le plan comme diagnostic, puis vérifie le rendu à l'écoute; le score ne remplace jamais le jugement humain.

## Choisir le moteur

- **Gemini 3.8** convient à une voix expressive, à un style de narration distinct ou au mode Duo avec des tours attribués à `Locuteur 1` et `Locuteur 2`. Il utilise la clé AI Studio configurée et les quotas du compte; ne présume pas qu'une requête est gratuite si Google indique une facturation ou un Tier 1.
- **Edge TTS** est le choix local gratuit lorsque la disponibilité, la cadence et la reprise prosodique par paragraphes sont prioritaires. Le texte ne doit contenir aucune syntaxe SSML ou balise d'acteur.
- Le clonage `replicated` reste différé et bloqué. N'utilise jamais `texttospeech.googleapis.com`.

## Protocole Gemini 3.8 sans dérive

Commence par le style vide (**Naturel pur**). Si une direction est réellement nécessaire, ajoute une consigne courte et constante de 3 à 6 mots en anglais; évite les consignes longues et les mots comme `quiet`, `flat`, `monotone`, `careful` ou `no rush`. Le protocole du moteur filtre les anciennes didascalies entre crochets et les balises non prises en charge. Pour le Duo, écris les préfixes `Locuteur 1:` / `Locuteur 2:` sur des lignes dédiées : les préfixes sont retirés avant synthèse et les métadonnées identifient le locuteur.

## Audition obligatoire avant narration complète

1. Prépare un **Hook d'environ 20 secondes** et lance une génération avec `purpose: "audition"`.
2. Examine `oralAudit`, écoute la prise entière et valide manuellement timbre, prononciation, rythme et intention.
3. Corrige le texte ou le style si nécessaire, puis seulement lance `purpose: "full_narration"` avec la même direction validée.
4. Garde chaque prise candidate en attente d'une validation humaine avant insertion éditoriale.

## Mastering et retouche

Choisis `masteringProfile` explicitement lorsqu'un rendu l'exige; `documentary_warm` est le défaut.

- `documentary_warm` : narration documentaire chaleureuse, présence douce et compression modérée.
- `podcast_close` : voix plus proche et dense, utile pour une conversation ou un récit intime.
- `clean_broadcast` : traitement léger pour une source déjà équilibrée.
- `raw` : aucun EQ, compression, tapis de room tone ni normalisation forcée; seuls les traitements de silence demandés restent actifs.

Après écoute, corrige chirurgicalement le segment qui pose problème, puis compare-le au contexte avant de remplacer la prise. Ne régénère pas toute une narration pour une faute isolée. Les réglages de traitement ne réparent ni une phrase confuse ni une mauvaise prononciation source.
