# Pilotage CEF de la page Google

Commandes réelles de `native/track-content-desktop/agent-control.mjs`, notée `$Control`. Il n'existe **aucune** commande générique `click`, `fill`, `read` ou `download` : le geste passe par `cdp`.

## Ouvrir et retrouver la cible

```powershell
node $Control status
node $Control browser 'https://www.gstatic.com/cloud-site-ux/text_to_speech/text_to_speech.min.html'
node $Control targets chrome_sites
```

La page publique `https://cloud.google.com/text-to-speech` embarque la démo dans une iframe cross-origin vers cette URL `gstatic`; l'ouvrir directement donne un DOM au premier niveau, sans traverser l'iframe. `https://aistudio.google.com/generate-speech` reste l'autre surface possible, avec un compte Google.

### Contrat de la page de démo (relevé le 2026-11-10)

Application Polymer `ts-app`. Ce qui est vérifié en session réelle :

| Élément | Sélecteur / propriété |
|---|---|
| Texte à lire | `ts-app.__data.textInput` |
| Style instructions | `ts-app.__data.promptInput` |
| Modèle | `ts-app.modelsAvailable[]` (`{id, name}`) puis `modelSelected` |
| Langue | `ts-app.languagesAvailable[]` (`{code, name, voices}`) puis `languageSelected` |
| Voix | `ts-app.variantsAvailable[]` (identifiants `xx-XX-Chirp3-HD-Nom`) puis `voiceSelected` |
| Bouton | `ts-app` → shadow → `ts-button` → shadow → `paper-button` (`SPEAK IT`) |
| État | `ts-app.__data.audio.state` (`idle` / chargement / `finished`) |
| Audio produit | `ts-app.__data.audio.content.src`, un `data:audio/wav;base64,…` complet |
| Requête envoyée | `ts-app.__data.requestObject` (`input.text`, `input.prompt`, `voice.{languageCode,name,modelName}`) |
| Défi | `ts-app.__data.shouldShowCaptcha` |

Affecter les propriétés Polymer (`app.textInput = …`) met bien à jour l'interface et le corps envoyé : vérifié. Le pilote `tools/gemini-tts-demo.mjs` applique ce contrat, puis relit `requestObject` pour refuser un audio dont le texte diffère de la demande.

Ne jamais lire `captchaToken` ni aucun jeton de la page. Un `shouldShowCaptcha` vrai ou un `BROWSER_MANUAL_HANDOFF` arrête le pilotage : l'humain termine la vérification, on reprend `browser-mode controlled`, on redécouvre les cibles et on relance.

`browser` force le mode piloté et initialise CEF. Les `target_id` changent au redémarrage et après tout changement de mode : les redécouvrir, ne jamais réutiliser un identifiant d'une session précédente.

`targets` échoue avec `BROWSER_MANUAL_HANDOFF` dès que la surface est en mode manuel. C'est le signal d'arrêt, pas un plantage.

## Cadrage du mode manuel

Une redirection vers `accounts.google.com`, un titre « just a moment », « un instant », « checking your browser » ou un chemin `/cdn-cgi/challenge-platform/` bascule le navigateur en manuel et coupe CDP. Laisser l'humain terminer la connexion dans la fenêtre Track Content, attendre son signal explicite, puis :

```powershell
node $Control browser-mode controlled
node $Control targets chrome_sites
```

Revenir en piloté ferme et rouvre le composant CEF : les cibles sont nouvelles. Aucun script injecté, aucune identité de navigateur modifiée, aucun CAPTCHA automatisé.

## Requêtes CDP

`cdp` prend un fichier JSON dont les clés sont strictement `surface`, `target_id` (facultatif), `method`, `params`. Transport loopback seulement, réponse plafonnée 32 Mio, délai 15 s.

Lire la page, texte borné :

```json
{
  "surface": "chrome_sites",
  "target_id": "<id>",
  "method": "Runtime.evaluate",
  "params": {
    "expression": "(() => ({ title: document.title, url: location.origin + location.pathname, buttons: [...document.querySelectorAll('button')].filter(b => b.getClientRects().length).slice(0, 40).map(b => ({ label: (b.innerText || '').trim().slice(0, 120), disabled: b.disabled })) }))()",
    "returnByValue": true
  }
}
```

Ne lire que du contenu public de page. Ni cookies, ni stockage, ni en-têtes, ni mots de passe, ni valeurs de jetons d'URL, ni informations de compte.

Saisir : repérer un éditeur unique, le focus, puis `Input.insertText`, et relire obligatoirement le texte réellement présent.

```json
{ "surface": "chrome_sites", "target_id": "<id>", "method": "Input.insertText", "params": { "text": "Texte de narration." } }
```

Cliquer : d'abord localiser par `Runtime.evaluate` — libellé unique, activé, au moins 1×1 px, dans le viewport, `document.elementFromPoint` confirmant qu'il n'est pas recouvert — puis envoyer trois événements souris sur le centre :

```json
{ "surface": "chrome_sites", "target_id": "<id>", "method": "Input.dispatchMouseEvent", "params": { "type": "mousePressed", "x": 812, "y": 344, "button": "left", "buttons": 1, "clickCount": 1 } }
```

`mouseMoved`, puis `mousePressed`, puis `mouseReleased` avec `buttons: 0`. Une entrée souris envoyée n'est jamais un succès : relecture de la page et capture avant de conclure. Un clic DOM sans effet visible n'est pas une soumission.

`flow-ui.mjs` ne sert pas ici : il refuse toute URL hors des hôtes Flow et exige une correspondance exacte du brouillon. Les requêtes ci-dessus sont à construire à la main.

## Vérification visuelle

```powershell
node $Control screenshot chrome_sites C:\absolute\chemin\page.png <target_id>
```

Chemin absolu, `.png`, écriture exclusive.

## Récupérer le fichier audio

Sur la page de démo, l'audio n'a pas besoin d'un téléchargement : il est déjà dans la page. `tools/gemini-tts-demo.mjs` lit `data:audio/wav;base64` sur `ts-app.__data.audio.content.src`, décode, vérifie l'en-tête RIFF/WAVE, puis écrit le fichier avec durée et SHA-256. Un data URL d'un autre type est refusé plutôt que ré-empaqueté.

Sur une page qui ne l'expose pas (AI Studio), l'audio est un `blob:` ; la surface `chrome_sites` autorise les téléchargements `blob:` et `data:`. Les extensions acceptées incluent `wav`, `mp3` et `ogg`, alignées sur ce que l'import média sait vérifier par en-tête de fichier.

Le fichier tombe dans :

```text
%USERPROFILE%\.track-content\TrackContent\Desktop\cef-browser\manual-downloads\
%USERPROFILE%\.track-content\TrackContent\Desktop\cef-browser\manual-downloads\receipts\
```

Aucune commande agent n'expose l'état d'un téléchargement : vérifier le disque et le reçu. Un téléchargement présent ne prouve pas une association au projet — c'est l'import officiel qui l'établit.

## Arrêts obligatoires

- Demande de connexion ou de vérification : stopper le pilotage, attendre l'humain.
- Demande de carte, d'abonnement ou de crédit : stopper, signaler, ne pas contourner.
- Timeout après envoi : état incertain. Relire la page avant de retenter. Aucune boucle de clics, aucun rejeu d'une entrée déjà dispatchée.
- L'orchestrateur réserve la session navigateur à un seul agent.
