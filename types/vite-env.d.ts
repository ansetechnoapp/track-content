/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_TRACK_APP_PORT?: string;
  readonly VITE_TRACK_SPEECH_PORT?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
