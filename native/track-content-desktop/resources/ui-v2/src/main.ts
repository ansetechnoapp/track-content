import { mount } from 'svelte';
import './styles/tokens.css';
import './styles/shell.css';
import './styles/studio.css';
import App from './App.svelte';

const app = mount(App, {
  target: document.getElementById('app')!,
});

export default app;
