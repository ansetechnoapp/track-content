<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../Icon.svelte';
  import WorkspaceChannelNichesTab from './WorkspaceChannelNichesTab.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import type {
    WorkspaceAutonomyMode,
    WorkspaceChannelSummary,
    WorkspacePlatform,
  } from '../../lib/types';

  const PLATFORM_LABELS: Record<WorkspacePlatform, string> = { youtube: 'YouTube', tiktok: 'TikTok' };

  let unlockPin = $state('');
  let switchAccountId = $state('');
  let switchPin = $state('');
  let showAccountSwitch = $state(false);
  let accountName = $state('');
  let accountEmail = $state('');
  let accountColor = $state('');
  let currentPin = $state('');
  let nextPin = $state('');
  let autonomyMode = $state<WorkspaceAutonomyMode>('autopilot');
  let preferredLanguage = $state('fr');
  let decisionStyle = $state<'concise' | 'detailed'>('concise');
  let autoOpenTimecode = $state(true);
  let directivesText = $state('');
  let createHandle = $state('');
  let createName = $state('');
  let createPin = $state('');
  let activateCreatedAccount = $state(false);
  let selectedChannelId = $state('');
  let isNewChannel = $state(false);
  let channelName = $state('');
  let channelSlug = $state('');
  let channelTopic = $state('');
  let channelLanguage = $state('fr');
  let channelFormat = $state<'16:9' | '9:16'>('16:9');
  let channelPlatform = $state<WorkspacePlatform>('youtube');
  let channelHandle = $state('');
  let channelSessionId = $state('');
  let channelColor = $state('');
  let channelDescription = $state('');
  let editorialPromise = $state('');
  let targetAudience = $state('');
  let targetDurationSec = $state(600);
  let targetCutIntervalSec = $state(3.5);
  let targetLufs = $state(-14);
  let defaultWorldId = $state('');
  let defaultRecipeId = $state('');
  let toneKeywords = $state('');
  let avoidRules = $state('');
  let preferredSkills = $state('');
  let referenceNotes = $state('');

  const activeProjects = $derived(app.data?.projects.active ?? []);
  const selectedChannel = $derived(
    workspaceHub.channels.find((channel) => channel.channelId === selectedChannelId) ??
      workspaceHub.activeChannel,
  );

  $effect(() => {
    const account = workspaceHub.activeAccount;
    if (!account) return;
    if (!switchAccountId) switchAccountId = account.accountId;
    accountName = account.displayName;
    accountEmail = account.email;
    accountColor = account.avatarColor;
    autonomyMode = account.collabPreferences.autonomyMode;
    preferredLanguage = account.collabPreferences.preferredLanguage;
    decisionStyle = account.collabPreferences.decisionStyle;
    autoOpenTimecode = account.collabPreferences.autoOpenReviewTimecode;
    directivesText = account.collabPreferences.agentDirectives.join('\n');
  });

  $effect(() => {
    if (!isNewChannel && !selectedChannelId && workspaceHub.activeChannel) {
      selectedChannelId = workspaceHub.activeChannel.channelId;
    }
    const channel = selectedChannel;
    if (!channel || isNewChannel) return;
    channelName = channel.name;
    channelSlug = channel.slug;
    channelTopic = channel.nicheTopic;
    channelLanguage = channel.language;
    channelFormat = channel.targetFormat === '9:16' ? '9:16' : '16:9';
    channelPlatform = channel.platform;
    channelHandle = channel.externalHandle ?? '';
    channelSessionId = channel.cefSessionId ?? '';
    channelColor = channel.accentColor;
    channelDescription = channel.description;
    editorialPromise = channel.dna.editorialPromise;
    targetAudience = channel.dna.targetAudience;
    targetDurationSec = channel.dna.targetDurationSec;
    targetCutIntervalSec = channel.dna.targetCutIntervalSec;
    targetLufs = channel.dna.targetLufs;
    defaultWorldId = channel.dna.defaultWorldId ?? '';
    defaultRecipeId = channel.dna.defaultRecipeId ?? '';
    toneKeywords = channel.dna.toneKeywords.join('\n');
    avoidRules = channel.dna.avoidRules.join('\n');
    preferredSkills = channel.dna.preferredSkills.join('\n');
    referenceNotes = channel.dna.referenceNotes;
  });

  $effect(() => {
    if (workspaceHub.modalTab !== 'channels' || workspaceHub.locked) return;
    untrack(() => run(workspaceHub.loadBrowserSessions()));
  });

  /** Une session reliée reste affichée même si la liste n’a pas pu être lue. */
  const sessionOptions = $derived(
    !channelSessionId || workspaceHub.browserSessions.some((session) => session.id === channelSessionId)
      ? workspaceHub.browserSessions
      : [...workspaceHub.browserSessions, { id: channelSessionId, name: 'Session reliée' }],
  );
  const linkedChannelId = $derived(
    !isNewChannel && selectedChannel?.platform === channelPlatform ? selectedChannel.externalChannelId : null,
  );

  function channelSubtitle(channel: WorkspaceChannelSummary): string {
    return `${PLATFORM_LABELS[channel.platform]} · ${channel.nicheTopic || channel.slug}`;
  }

  /** Le pseudo appartient à la plateforme quittée ; format et durée ne changent que pour une nouvelle chaîne. */
  function changePlatform(next: WorkspacePlatform): void {
    if (next === channelPlatform) return;
    channelPlatform = next;
    channelHandle = !isNewChannel && selectedChannel?.platform === next ? (selectedChannel.externalHandle ?? '') : '';
    if (!isNewChannel) return;
    channelFormat = next === 'tiktok' ? '9:16' : '16:9';
    targetDurationSec = next === 'tiktok' ? 60 : 600;
  }

  function lines(value: string): string[] {
    return value.split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
  }

  function run(action: Promise<unknown>): void {
    void action.catch((error: unknown) => {
      workspaceHub.error = error instanceof Error ? error.message : String(error);
    });
  }

  function selectChannel(channelId: string): void {
    selectedChannelId = channelId;
    isNewChannel = false;
  }

  function newChannel(): void {
    selectedChannelId = '';
    isNewChannel = true;
    channelName = '';
    channelSlug = '';
    channelTopic = '';
    channelLanguage = 'fr';
    channelFormat = '16:9';
    channelPlatform = 'youtube';
    channelHandle = '';
    channelSessionId = '';
    channelColor = '';
    channelDescription = '';
    editorialPromise = '';
    targetAudience = '';
    targetDurationSec = 600;
    targetCutIntervalSec = 3.5;
    targetLufs = -14;
    defaultWorldId = '';
    defaultRecipeId = '';
    toneKeywords = '';
    avoidRules = '';
    preferredSkills = '';
    referenceNotes = '';
  }

  async function saveAccount(): Promise<void> {
    const collabPreferences = {
      autonomyMode,
      preferredLanguage,
      decisionStyle,
      autoOpenReviewTimecode: autoOpenTimecode,
      agentDirectives: lines(directivesText),
    };
    const payload = {
      displayName: accountName,
      email: accountEmail,
      avatarColor: accountColor,
      collabPreferences,
      ...(currentPin ? { currentPin } : {}),
      ...(nextPin ? { pin: nextPin } : {}),
    };
    if (workspaceHub.activeAccount) {
      await workspaceHub.updateAccount(workspaceHub.activeAccount.accountId, payload);
      currentPin = '';
      nextPin = '';
    }
  }

  async function createAccount(): Promise<void> {
    await workspaceHub.createAccount(
      { handle: createHandle, displayName: createName, pin: createPin || null },
      activateCreatedAccount,
    );
    createHandle = '';
    createName = '';
    createPin = '';
  }

  async function saveChannel(): Promise<void> {
    const request = {
      name: channelName,
      slug: channelSlug || undefined,
      nicheTopic: channelTopic,
      language: channelLanguage,
      targetFormat: channelFormat,
      platform: channelPlatform,
      externalHandle: channelHandle.trim() || null,
      cefSessionId: channelSessionId || null,
      accentColor: channelColor,
      description: channelDescription,
      dna: {
        editorialPromise,
        targetAudience,
        targetDurationSec,
        targetCutIntervalSec,
        targetLufs,
        defaultWorldId: defaultWorldId || null,
        defaultRecipeId: defaultRecipeId || null,
        toneKeywords: lines(toneKeywords),
        avoidRules: lines(avoidRules),
        preferredSkills: lines(preferredSkills),
        referenceNotes,
      },
    };
    if (isNewChannel) {
      await workspaceHub.createChannel(request, true);
      isNewChannel = false;
      if (workspaceHub.activeChannel) selectedChannelId = workspaceHub.activeChannel.channelId;
    } else if (selectedChannel) {
      await workspaceHub.updateChannel(selectedChannel.channelId, request);
    }
  }

  async function assignProject(projectId: string, channelId: string, role: 'production' | 'benchmark'): Promise<void> {
    if (!channelId) return;
    await workspaceHub.assignProject(projectId, channelId, role);
  }
</script>

<div class="workspace-modal-backdrop" role="presentation" onclick={(event) => {
  if (event.target === event.currentTarget && !workspaceHub.locked) workspaceHub.closeModal();
}}>
  <div class="workspace-modal" role="dialog" aria-modal="true" aria-labelledby="workspace-title" tabindex="-1">
    <header class="workspace-modal-header">
      <div>
        <h2 id="workspace-title">{workspaceHub.locked ? 'Session verrouillée' : 'Comptes & Chaînes'}</h2>
        <p>Profils locaux, préférences de collaboration et ADN éditorial.</p>
      </div>
      {#if !workspaceHub.locked}
        <button type="button" class="icon-close" aria-label="Fermer" onclick={() => workspaceHub.closeModal()}>
          <Icon name="close" size={15} />
        </button>
      {/if}
    </header>

    {#if workspaceHub.error}
      <div class="workspace-error" role="alert">{workspaceHub.error}</div>
    {/if}

    {#if workspaceHub.locked}
      <div class="unlock-panel">
        <div class="workspace-avatar" style={`--workspace-accent:${workspaceHub.activeAccount?.avatarColor ?? 'var(--accent)'}`}>
          {workspaceHub.activeAccount?.displayName.slice(0, 1).toUpperCase()}
        </div>
        <h3>{workspaceHub.activeAccount?.displayName}</h3>
        <p>@{workspaceHub.activeAccount?.handle}</p>
        <form onsubmit={(event) => {
          event.preventDefault();
          run(workspaceHub.unlockAccount(unlockPin).then(() => (unlockPin = '')));
        }}>
          <label>Code PIN ou mot de passe
            <input bind:value={unlockPin} type="password" autocomplete="current-password" required />
          </label>
          <button type="submit" class="primary-button" disabled={workspaceHub.loading}>
            {workspaceHub.loading ? 'Vérification…' : 'Déverrouiller'}
          </button>
        </form>
        <button type="button" class="text-button" onclick={() => (showAccountSwitch = !showAccountSwitch)}>
          Changer de compte
        </button>
        {#if showAccountSwitch}
          <div class="account-switch">
            <select bind:value={switchAccountId} aria-label="Compte à ouvrir">
              <option value="">Choisir un compte</option>
              {#each workspaceHub.accounts as account (account.accountId)}
                <option value={account.accountId}>{account.displayName} · @{account.handle}</option>
              {/each}
            </select>
            <input bind:value={switchPin} type="password" placeholder="PIN si nécessaire" autocomplete="current-password" />
            <button type="button" class="secondary-button" disabled={!switchAccountId || workspaceHub.loading} onclick={() => {
              run(workspaceHub.loginAccount(switchAccountId, switchPin || undefined).then(() => (switchPin = '')));
            }}>Ouvrir ce compte</button>
          </div>
        {/if}
      </div>
    {:else}
      <nav class="workspace-tabs" aria-label="Gestion workspace">
        <button class:active={workspaceHub.modalTab === 'niches'} onclick={() => (workspaceHub.modalTab = 'niches')}>Chaînes &amp; Multi-Niches</button>
        <button class:active={workspaceHub.modalTab === 'channels'} onclick={() => (workspaceHub.modalTab = 'channels')}>ADN &amp; Réglages</button>
        <button class:active={workspaceHub.modalTab === 'projects'} onclick={() => (workspaceHub.modalTab = 'projects')}>Projets par niche</button>
        <button class:active={workspaceHub.modalTab === 'account'} onclick={() => (workspaceHub.modalTab = 'account')}>Compte &amp; Collaboration</button>
      </nav>

      {#if workspaceHub.modalTab === 'niches'}
        <WorkspaceChannelNichesTab />
      {:else if workspaceHub.modalTab === 'account'}
        <div class="workspace-content">
          <section class="workspace-card">
            <h3>Compte actif</h3>
            <div class="account-switch-row">
              <select bind:value={switchAccountId} aria-label="Changer de compte">
                {#each workspaceHub.accounts as account (account.accountId)}
                  <option value={account.accountId}>{account.displayName} · @{account.handle}</option>
                {/each}
              </select>
              <input bind:value={switchPin} type="password" placeholder="PIN du compte" autocomplete="current-password" />
              <button type="button" class="secondary-button" disabled={!switchAccountId || switchAccountId === workspaceHub.activeAccount?.accountId || workspaceHub.loading} onclick={() => {
                run(workspaceHub.loginAccount(switchAccountId, switchPin || undefined).then(() => (switchPin = '')));
              }}>Se connecter</button>
            </div>
            <form onsubmit={(event) => {
              event.preventDefault();
              run(saveAccount());
            }}>
              <div class="form-grid">
                <label>Nom affiché<input bind:value={accountName} maxlength="80" required /></label>
                <label>Courriel<input bind:value={accountEmail} type="email" maxlength="254" /></label>
                <label>Couleur avatar<input bind:value={accountColor} placeholder="#4E9AF1" /></label>
                <label>Langue préférée<input bind:value={preferredLanguage} maxlength="16" /></label>
                <label>Mode d’autonomie agent
                  <select bind:value={autonomyMode}>
                    <option value="autopilot">Autopilote</option>
                    <option value="guided">Guidé</option>
                    <option value="review_all">Revue complète</option>
                  </select>
                </label>
                <label>Style de décision
                  <select bind:value={decisionStyle}>
                    <option value="concise">Concis</option>
                    <option value="detailed">Détaillé</option>
                  </select>
                </label>
              </div>
              <label class="check-row"><input type="checkbox" bind:checked={autoOpenTimecode} /> Ouvrir la revue au timecode concerné</label>
              <label>Directives personnelles pour les agents <span>Une règle courte par ligne (20 maximum)</span>
                <textarea bind:value={directivesText} rows="4" placeholder="Privilégier les sources primaires…"></textarea>
              </label>
              <div class="form-grid">
                <label>PIN actuel {#if workspaceHub.activeAccount?.hasPin}<input bind:value={currentPin} type="password" autocomplete="current-password" />{:else}<input value="Aucun PIN configuré" disabled />{/if}</label>
                <label>Nouveau PIN (facultatif)<input bind:value={nextPin} type="password" minlength="4" maxlength="128" autocomplete="new-password" /></label>
              </div>
              <div class="editor-actions">
                <button type="submit" class="primary-button" disabled={workspaceHub.loading}>Enregistrer le profil</button>
                {#if workspaceHub.activeAccount?.hasPin}
                  <button type="button" class="secondary-button" disabled={!currentPin || workspaceHub.loading} onclick={() => {
                    const account = workspaceHub.activeAccount;
                    if (!account) return;
                    run(workspaceHub.updateAccount(account.accountId, { currentPin, pin: null }).then(() => {
                      currentPin = '';
                      nextPin = '';
                    }));
                  }}>Retirer le PIN</button>
                {/if}
              </div>
            </form>
            <button type="button" class="secondary-button lock-button" disabled={!workspaceHub.activeAccount?.hasPin || workspaceHub.loading} onclick={() => run(workspaceHub.lockAccount())}>
              <Icon name="lock" size={13} /> Verrouiller ce compte
            </button>
          </section>

          <section class="workspace-card">
            <h3>Créer un compte</h3>
            <form onsubmit={(event) => {
              event.preventDefault();
              run(createAccount());
            }}>
              <div class="form-grid">
                <label>Handle<input bind:value={createHandle} minlength="2" maxlength="32" pattern="[A-Za-z0-9_-]+" required /></label>
                <label>Nom affiché<input bind:value={createName} maxlength="80" required /></label>
                <label>PIN facultatif<input bind:value={createPin} type="password" minlength="4" maxlength="128" autocomplete="new-password" /></label>
              </div>
              <label class="check-row"><input type="checkbox" bind:checked={activateCreatedAccount} /> Activer après création</label>
              <button type="submit" class="secondary-button" disabled={workspaceHub.loading}>Créer le compte</button>
            </form>
          </section>
        </div>
      {:else if workspaceHub.modalTab === 'channels'}
        <div class="workspace-content">
          <section class="workspace-card channel-list">
            <h3>Chaînes du compte</h3>
            {#each workspaceHub.channels as channel (channel.channelId)}
              <button type="button" class:active={channel.channelId === selectedChannelId} onclick={() => selectChannel(channel.channelId)}>
                <span class="channel-color" style={`--workspace-accent:${channel.accentColor}`}></span>
                <span>{channel.name}<small>{channelSubtitle(channel)}</small></span>
                <small>{channel.projectCount}</small>
              </button>
            {/each}
            <button type="button" class="secondary-button" onclick={newChannel}>+ Nouvelle niche</button>
          </section>
          <section class="workspace-card channel-editor">
            <h3>{isNewChannel ? 'Nouvelle chaîne / niche' : 'ADN éditorial'}</h3>
            <form onsubmit={(event) => {
              event.preventDefault();
              run(saveChannel());
            }}>
              <div class="form-grid">
                <label>Nom<input bind:value={channelName} maxlength="80" required /></label>
                <label>Slug facultatif<input bind:value={channelSlug} maxlength="48" pattern="[A-Za-z0-9-]*" /></label>
                <label>Thématique / niche<input bind:value={channelTopic} maxlength="240" /></label>
                <label>Langue<input bind:value={channelLanguage} maxlength="16" /></label>
                <label>Plateforme
                  <select value={channelPlatform} onchange={(event) => changePlatform(event.currentTarget.value as WorkspacePlatform)}>
                    {#each Object.entries(PLATFORM_LABELS) as [id, label] (id)}<option value={id}>{label}</option>{/each}
                  </select>
                </label>
                <label>Format
                  <select bind:value={channelFormat}><option value="16:9">16:9</option><option value="9:16">9:16</option></select>
                </label>
                <label>Compte public<input bind:value={channelHandle} maxlength="65" placeholder="@pseudo" />
                  {#if linkedChannelId}<span>Chaîne reliée : {linkedChannelId}</span>{/if}
                </label>
                <label>Session du navigateur
                  <select bind:value={channelSessionId}>
                    <option value="">Aucune session</option>
                    {#each sessionOptions as session (session.id)}<option value={session.id}>{session.name}</option>{/each}
                  </select>
                </label>
                <label>Couleur accent<input bind:value={channelColor} placeholder="#7AC8C5" /></label>
              </div>
              <label>Description<textarea bind:value={channelDescription} rows="2"></textarea></label>
              <div class="form-grid">
                <label>Promesse éditoriale<textarea bind:value={editorialPromise} rows="2"></textarea></label>
                <label>Audience cible<textarea bind:value={targetAudience} rows="2"></textarea></label>
                <label>Durée cible (s)<input bind:value={targetDurationSec} type="number" min="10" max="7200" /></label>
                <label>Intervalle de coupe (s)<input bind:value={targetCutIntervalSec} type="number" min="0.5" max="30" step="0.1" /></label>
                <label>Cible LUFS<input bind:value={targetLufs} type="number" min="-24" max="-8" step="0.1" /></label>
                <label>World par défaut<input bind:value={defaultWorldId} placeholder="doc-paper" /></label>
                <label>Recette par défaut<input bind:value={defaultRecipeId} placeholder="documentary-story" /></label>
              </div>
              <label>Mots-clés de ton <span>Un par ligne (12 maximum)</span><textarea bind:value={toneKeywords} rows="2"></textarea></label>
              <label>Règles à éviter <span>Une par ligne (20 maximum)</span><textarea bind:value={avoidRules} rows="2"></textarea></label>
              <label>Skills privilégiés <span>Un par ligne (20 maximum)</span><textarea bind:value={preferredSkills} rows="2"></textarea></label>
              <label>Notes de référence <textarea bind:value={referenceNotes} maxlength="4000" rows="3"></textarea></label>
              <div class="editor-actions">
                <button type="submit" class="primary-button" disabled={workspaceHub.loading}>Enregistrer l’ADN</button>
                {#if selectedChannel && !isNewChannel && selectedChannel.channelId !== workspaceHub.activeChannel?.channelId}
                  <button type="button" class="secondary-button" disabled={workspaceHub.loading} onclick={() => {
                    run(workspaceHub.activateChannel(selectedChannel.channelId));
                  }}>Activer cette chaîne</button>
                {/if}
                {#if selectedChannel && !isNewChannel}
                  <button type="button" class="secondary-button" disabled={workspaceHub.channels.filter((channel) => !channel.archived).length <= 1 || workspaceHub.loading} onclick={() => {
                    const channelId = selectedChannel.channelId;
                    run(workspaceHub.updateChannel(channelId, { archived: true }).then(() => {
                      selectedChannelId = workspaceHub.activeChannel?.channelId ?? '';
                    }));
                  }}>Archiver</button>
                {/if}
              </div>
            </form>
          </section>
        </div>
      {:else}
        <div class="workspace-content projects-content">
          <section class="workspace-card">
            <h3>Projets actifs · {activeProjects.length}</h3>
            {#each activeProjects as project (project.project_id)}
              <div class="project-assignment">
                <div><strong>{project.title}</strong><small>{project.folder_id}</small></div>
                <select
                  aria-label={`Niche du projet ${project.title}`}
                  value={workspaceHub.projectChannelMap[project.project_id]?.channelId ?? (workspaceHub.activeChannel?.isDefault ? workspaceHub.activeChannel.channelId : '')}
                  onchange={(event) => run(assignProject(project.project_id, event.currentTarget.value, workspaceHub.projectChannelMap[project.project_id]?.role ?? 'production'))}
                >
                  <option value="" disabled>Choisir une niche…</option>
                  {#each workspaceHub.channels as channel (channel.channelId)}
                    <option value={channel.channelId}>{channel.name}</option>
                  {/each}
                </select>
                <select
                  aria-label={`Rôle du projet ${project.title}`}
                  value={workspaceHub.projectChannelMap[project.project_id]?.role ?? 'production'}
                  onchange={(event) => {
                    const channelId = workspaceHub.projectChannelMap[project.project_id]?.channelId ?? workspaceHub.activeChannel?.channelId;
                    if (channelId) run(assignProject(project.project_id, channelId, event.currentTarget.value as 'production' | 'benchmark'));
                  }}
                >
                  <option value="production">Production</option>
                  <option value="benchmark">Benchmark</option>
                </select>
              </div>
            {/each}
          </section>
        </div>
      {/if}
    {/if}

    {#if !workspaceHub.locked}
      <footer class="workspace-modal-footer">
        <span>{workspaceHub.accountCount} comptes · {workspaceHub.channelCount} chaînes · {workspaceHub.projectCount} projets</span>
        <button type="button" class="secondary-button" onclick={() => workspaceHub.closeModal()}>Fermer</button>
      </footer>
    {/if}
  </div>
</div>

<style>
  .workspace-modal-backdrop {
    position: fixed;
    z-index: 1000;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 22px;
    background: color-mix(in srgb, var(--bg-app) 78%, transparent);
  }
  .workspace-modal {
    display: flex;
    flex-direction: column;
    width: min(940px, 96vw);
    max-height: min(850px, 94vh);
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--bg-panel);
    color: var(--text-primary);
    box-shadow: var(--shadow-floating);
  }
  .workspace-modal-header,
  .workspace-modal-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }
  .workspace-modal-header h2,
  .workspace-card h3,
  .unlock-panel h3 { margin: 0; }
  .workspace-modal-header p,
  .unlock-panel p { margin: 4px 0 0; color: var(--text-muted); font-size: 12px; }
  .workspace-modal-footer {
    border-top: 1px solid var(--border);
    border-bottom: 0;
    color: var(--text-muted);
    font-size: 11px;
  }
  .icon-close {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .icon-close:hover { background: var(--bg-surface-hover); color: var(--text-primary); }
  .workspace-tabs { display: flex; gap: 4px; padding: 8px 14px 0; border-bottom: 1px solid var(--border); }
  .workspace-tabs button {
    padding: 8px 10px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .workspace-tabs button.active { border-bottom-color: var(--accent); color: var(--text-primary); }
  .workspace-content { display: flex; gap: 12px; min-height: 0; overflow: auto; padding: 14px; }
  .workspace-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
    padding: 14px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--bg-surface);
  }
  .workspace-content > .workspace-card { flex: 1; }
  .workspace-card h3 { font-size: 13px; }
  .workspace-card form { display: flex; flex-direction: column; gap: 10px; }
  .workspace-card label,
  .unlock-panel label { display: flex; flex-direction: column; gap: 5px; color: var(--text-secondary); font-size: 11px; }
  .workspace-card label span { color: var(--text-muted); font-size: 10px; }
  .workspace-card input:not([type='checkbox']),
  .workspace-card select,
  .workspace-card textarea,
  .unlock-panel input,
  .account-switch input,
  .account-switch select,
  .account-switch-row input,
  .account-switch-row select,
  .project-assignment select {
    min-width: 0;
    padding: 7px 8px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-panel);
    color: var(--text-primary);
    font: inherit;
    font-size: 12px;
  }
  .workspace-card textarea { resize: vertical; }
  .form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 9px; }
  .check-row { flex-direction: row !important; align-items: center; }
  .primary-button,
  .secondary-button,
  .text-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    width: fit-content;
    min-height: 30px;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-surface-hover);
    color: var(--text-primary);
    font: inherit;
    font-size: 11px;
    cursor: pointer;
  }
  .primary-button { border-color: var(--accent); background: var(--accent); color: var(--accent-fg); }
  .text-button { border: 0; background: transparent; color: var(--accent); }
  button:disabled { opacity: 0.55; cursor: not-allowed; }
  .account-switch-row { display: grid; grid-template-columns: 1.2fr 1fr auto; gap: 6px; }
  .lock-button { align-self: flex-start; }
  .workspace-error { margin: 10px 14px 0; padding: 8px 10px; border: 1px solid var(--error); border-radius: 6px; color: var(--error); font-size: 11px; }
  .unlock-panel { display: flex; flex-direction: column; align-items: center; gap: 8px; width: min(360px, calc(100% - 32px)); margin: auto; padding: 28px 0; }
  .workspace-avatar { display: grid; place-items: center; width: 54px; height: 54px; border-radius: 50%; background: var(--workspace-accent); color: var(--accent-fg); font-size: 22px; font-weight: 700; }
  .unlock-panel form { display: flex; flex-direction: column; gap: 10px; width: 100%; margin-top: 10px; }
  .account-switch { display: flex; flex-direction: column; gap: 8px; width: 100%; margin-top: 8px; }
  .channel-list { flex: 0 0 225px !important; }
  .channel-list > button:not(.secondary-button) {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
  }
  .channel-list > button.active { border-color: var(--accent); background: var(--bg-surface-hover); }
  .channel-list > button span:nth-child(2) { flex: 1; }
  .channel-list small,
  .project-assignment small { display: block; color: var(--text-muted); font-size: 10px; }
  .channel-color { width: 8px; height: 8px; border-radius: 50%; background: var(--workspace-accent); }
  .channel-editor { flex: 1.5 !important; }
  .editor-actions { display: flex; gap: 8px; }
  .projects-content > .workspace-card { gap: 7px; }
  .project-assignment { display: grid; grid-template-columns: minmax(100px, 1fr) minmax(100px, 1fr) 120px; align-items: center; gap: 7px; padding: 6px 0; border-bottom: 1px solid var(--border); }
  .project-assignment strong { display: block; overflow: hidden; font-size: 11px; text-overflow: ellipsis; white-space: nowrap; }
  @media (max-width: 720px) {
    .workspace-content { flex-direction: column; }
    .channel-list { flex-basis: auto !important; }
    .form-grid { grid-template-columns: 1fr; }
    .project-assignment { grid-template-columns: 1fr 1fr; }
    .project-assignment > div { grid-column: 1 / -1; }
  }
</style>
