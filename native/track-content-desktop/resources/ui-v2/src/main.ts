import { mount } from 'svelte';
import './styles/tokens.css';
import './styles/shell.css';
import './styles/shell-overhaul.css';
import './styles/studio.css';
import App from './App.svelte';
import { installCaptureHook } from './lib/captureHook';

installCaptureHook();

const app = mount(App, {
  target: document.getElementById('app')!,
});

export default app;
