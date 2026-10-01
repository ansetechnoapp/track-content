**Ce fichier contient des remarques très importantes pour vous aider à mieux réaliser le montage vidéo de ce projet, mais aussi d'autres projets à l'avenir.**

::::::::::::::::::::::::::::::::::::::::::
:::::::::::::::::::::ce 30/09/2026 — 11:41
- Voici ce qui, à mon avis, doit être fait quand on présente ce type de montage vidéo
à un agent : premièrement, le contexte qui va lui permettre d'obtenir l'élément sur lequel il faut se baser pour comprendre ce qu'il faut faire
- Une fois l'élément qui permet de comprendre le contexte identifié, dans le cas de ce projet on a les légendes : on se concentre sur le texte, parce qu'il n'y a pas d'autre élément dans ce projet, même pas de vidéo ni d'audio, donc notre but est de réaliser l'audio puis les visuels
- Pour réaliser l'audio, l'agent peut se servir des voix habituellement utilisées dans le projet, listées sur la page « Nettoyage voix off » de l'interface web (`/tools?tool=voice`, composant `app/components/voice-polish-panel.tsx`)
Une fois l'audio obtenu, il insère automatiquement celui-ci dans la timeline
Ensuite on passe aux visuels. Pour les visuels, il faudra bien maîtriser les secondes de la timeline, parce que l'agent va réaliser grâce au code des visuels animés, comme on a l'habitude de le faire avec HyperFrames ou Remotion
- Une astuce à toujours utiliser avant de coder les visuels est de lister les prompts pour les images de toute la vidéo ; ce sont précisément ces images qui vont servir de bonne base et aider l'agent à coder les visuels pour la vidéo
- Une fois les prompts réalisés, l'agent peut dire à l'utilisateur de réaliser les images sur 'https://flow.google.com/' ou 'https://www.meta.ai/'
- Il est important de veiller à faire de jolies animations 
:::::::::::::::::::::
::::::::::::::::::::::::::::::::::::::::::