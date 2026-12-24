import { bridge } from '../../../lib/ipc';

/** Photographie l'aperçu tel qu'affiché : seul moyen de voir une scène dont le MP4 est périmé. */
export async function captureDesktopPreviewPng(): Promise<string> {
  const res = await bridge.call<{ path?: string; sha256?: string; zoneFallback?: boolean }>('desktop.screenshot', {
    zone: 'preview',
  });
  if (!res?.path || res.zoneFallback) throw new Error('Zone d’aperçu introuvable pour la capture.');
  const response = await fetch(bridge.mediaUrl(res.path, res.sha256));
  if (!response.ok) throw new Error('Capture de l’aperçu illisible.');
  const blob = await response.blob();
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error('Capture de l’aperçu illisible.'));
    reader.readAsDataURL(blob);
  });
}
