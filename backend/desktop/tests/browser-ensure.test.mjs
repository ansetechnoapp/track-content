import test from 'node:test';
import assert from 'node:assert/strict';
import { ensureBrowser, stopTrackContentProcessesForced } from '../agent-control/browser-ensure.mjs';

function makeSession({
  sessionId = 'win-1',
  state = 'running',
  processAlive = true,
  ipcConnected = true,
  viewCreated = true,
  controlled = true,
  activeProfile = 'default',
  closingError = null,
  presentationError = null,
} = {}) {
  return {
    session_id: sessionId,
    state: {
      project_id: 'projet-16',
      browser_profiles: {
        active_session_id: activeProfile,
        sessions: [
          { id: 'default', name: 'Personnel' },
          { id: 'broll', name: 'Recherche B-roll' },
        ],
        runtime: {
          state,
          process_alive: processAlive,
          ipc_connected: ipcConnected,
          view_created: viewCreated,
          controlled,
          closing_error: closingError,
          presentation_error: presentationError,
        },
      },
    },
  };
}

test('browser-ensure reuses healthy Desktop and CEF without relaunching', async () => {
  const submitted = [];
  let starts = 0;
  const session = makeSession();
  const result = await ensureBrowser(
    'track-content-desktop.exe',
    { url: 'https://labs.google/fx/tools/flow' },
    {
      delay: async () => {},
      native: async (_exe, args) => {
        if (args[0] === 'desktop' && args[1] === 'status') {
          return { protocol: 'track-content-desktop-live', schema_version: 1, sessions: [session] };
        }
        if (args[0] === 'browser' && args[1] === 'cdp') {
          return {
            surfaces: [
              { id: 'chrome_sites', connection_status: 'recorded_endpoint_process_verified', endpoint: 'http://127.0.0.1:9222' },
            ],
          };
        }
        throw new Error(`unexpected ${args.join(' ')}`);
      },
      selectSession: async () => session,
      targets: async () => ({
        surface: 'chrome_sites',
        targets: [{ id: 'tab-1', title: 'Flow', url: 'https://labs.google/fx/tools/flow/project/p1' }],
      }),
      startDesktop: async () => {
        starts++;
        return { session_ready: true };
      },
      submit: async (_exe, payload) => {
        submitted.push(payload);
        return { status: 'completed' };
      },
      listProcesses: async () => [],
    },
  );
  assert.equal(result.ok, true);
  assert.equal(result.status, 'ready');
  assert.equal(result.action_taken, 'reused');
  assert.equal(result.matched_target.id, 'tab-1');
  assert.equal(starts, 0);
  assert.equal(submitted.length, 0);
});

test('browser-ensure cold-starts Desktop and wakes CEF until targets respond without leaking timeoutMs into submit', async () => {
  const submitted = [];
  const submitOptsSeen = [];
  let desktopStarted = false;
  let cefTick = 0;
  const result = await ensureBrowser(
    'track-content-desktop.exe',
    { timeoutMs: '120000', agentId: 'tester' },
    {
      delay: async () => {},
      native: async (_exe, args) => {
        if (args[0] === 'desktop' && args[1] === 'status') {
          return {
            protocol: 'track-content-desktop-live',
            schema_version: 1,
            sessions: desktopStarted ? [makeSession()] : [],
          };
        }
        if (args[0] === 'browser' && args[1] === 'cdp') {
          return {
            surfaces: [
              {
                id: 'chrome_sites',
                connection_status: cefTick >= 2 ? 'recorded_endpoint_process_verified' : 'browser_not_started',
                endpoint: cefTick >= 2 ? 'http://127.0.0.1:9223' : null,
              },
            ],
          };
        }
        throw new Error(`unexpected ${args.join(' ')}`);
      },
      selectSession: async () => {
        cefTick++;
        return makeSession({
          state: cefTick >= 2 ? 'running' : 'stopped',
          processAlive: cefTick >= 2,
          ipcConnected: cefTick >= 2,
          viewCreated: cefTick >= 2,
        });
      },
      targets: async () => ({
        surface: 'chrome_sites',
        targets: [{ id: 'home-1', title: 'Signets', url: 'chrome://bookmarks/' }],
      }),
      startDesktop: async () => {
        desktopStarted = true;
        return { session_ready: true, pid: 4242 };
      },
      submit: async (_exe, payload, opts) => {
        submitted.push(payload.command);
        submitOptsSeen.push(opts);
        return { status: 'completed' };
      },
      listProcesses: async () => [],
    },
  );
  assert.equal(result.ok, true);
  assert.equal(result.action_taken, 'started_desktop_and_browser');
  assert.equal(result.targets_count, 1);
  assert.deepEqual(submitted, [
    {
      action: 'browser_navigate',
      url: 'https://www.google.com/',
    },
  ]);
  assert.deepEqual(submitOptsSeen, [{ agentId: 'tester' }]);
});

test('browser-ensure blocks active human gate without --force, auto-resumes idle manual browser, and forces clean recovery when --force is set', async () => {
  const gatedSession = {
    session_id: 'win-gate',
    state: {
      project_id: 'projet-16',
      browser: {
        activeSessionId: 'default',
        activePageId: 1,
        sessions: [{ id: 'default', name: 'Personnel' }],
        pages: [{ id: 1, url: 'https://accounts.google.com/v3/signin', title: 'Connexion' }],
        flow: { controlled: false, has_session: true, pending_open: false, requested_url: 'https://accounts.google.com/v3/signin' },
      },
    },
  };
  const manualRes = await ensureBrowser(
    'track-content-desktop.exe',
    {},
    {
      delay: async () => {},
      native: async (_exe, args) => {
        if (args[0] === 'desktop') {
          return { protocol: 'track-content-desktop-live', schema_version: 1, sessions: [gatedSession] };
        }
        return { surfaces: [{ id: 'chrome_sites', connection_status: 'manual_browser' }] };
      },
      selectSession: async () => gatedSession,
      targets: async () => ({ surface: 'chrome_sites', targets: [] }),
      listProcesses: async () => [],
    },
  );
  assert.equal(manualRes.ok, false);
  assert.equal(manualRes.status, 'manual_handoff');
  assert.equal(manualRes.human_gate, 'google_login');

  // Idle manual browser (no login/challenge) auto-promotes to controlled WITHOUT --force
  const idleSubmitted = [];
  let promoted = false;
  const idleManualSession = () => ({
    session_id: 'win-idle',
    state: {
      project_id: 'projet-16',
      browser: {
        activeSessionId: 'default',
        activePageId: 1,
        sessions: [{ id: 'default', name: 'Personnel' }],
        pages: [{ id: 1, url: 'https://n8n.io/pricing', title: 'Pricing - n8n' }],
        flow: { controlled: promoted, has_session: true, pending_open: false, nativeNavigationReady: true, requested_url: 'https://n8n.io/pricing' },
      },
    },
  });
  const autoPromotedRes = await ensureBrowser(
    'track-content-desktop.exe',
    { url: 'https://n8n.io/pricing' },
    {
      delay: async () => {},
      native: async (_exe, args) => {
        if (args[0] === 'desktop') {
          return { protocol: 'track-content-desktop-live', schema_version: 1, sessions: [idleManualSession()] };
        }
        return {
          surfaces: [
            {
              id: 'chrome_sites',
              connection_status: promoted ? 'recorded_endpoint_process_verified' : 'manual_browser',
              endpoint: promoted ? 'http://127.0.0.1:9229' : null,
            },
          ],
        };
      },
      selectSession: async () => idleManualSession(),
      targets: async () => ({
        surface: 'chrome_sites',
        targets: promoted ? [{ id: 't-n8n', title: 'Pricing - n8n', url: 'https://n8n.io/pricing' }] : [],
      }),
      submit: async (_exe, payload) => {
        idleSubmitted.push(payload.command);
        if (payload.command.action === 'browser_mode' && payload.command.controlled === true) {
          promoted = true;
        }
        return { status: 'completed' };
      },
      listProcesses: async () => [],
    },
  );
  assert.equal(autoPromotedRes.ok, true);
  assert.equal(autoPromotedRes.status, 'ready');
  assert.equal(autoPromotedRes.action_taken, 'resumed_controlled');
  assert.deepEqual(idleSubmitted[0], { action: 'browser_mode', controlled: true });

  // Hung desktop process without live session: fails clearly without --force
  await assert.rejects(
    ensureBrowser(
      'track-content-desktop.exe',
      {},
      {
        delay: async () => {},
        native: async () => ({ protocol: 'track-content-desktop-live', schema_version: 1, sessions: [] }),
        listProcesses: async () => [{ pid: 9001, name: 'track-content-desktop.exe', executable_path: 'C:\\track_content\\track-content-desktop.exe' }],
      },
    ),
    /--force/,
  );

  // Same hung desktop with --force kills verified orphan processes and relaunches cleanly
  let alivePids = [
    { pid: 9001, name: 'track-content-desktop.exe', executable_path: 'C:\\track_content\\track-content-desktop.exe' },
    { pid: 9002, name: 'track-content-browser.exe', executable_path: 'C:\\track_content\\track-content-browser.exe' },
  ];
  const killedPids = [];
  let restarted = false;
  const forcedRes = await ensureBrowser(
    'track-content-desktop.exe',
    { force: true },
    {
      delay: async () => {},
      native: async (_exe, args) => {
        if (args[0] === 'desktop') {
          return {
            protocol: 'track-content-desktop-live',
            schema_version: 1,
            sessions: restarted ? [makeSession()] : [],
          };
        }
        return {
          surfaces: [
            { id: 'chrome_sites', connection_status: restarted ? 'available' : 'browser_not_running', endpoint: 'http://127.0.0.1:9224' },
          ],
        };
      },
      listProcesses: async () => alivePids,
      closeMainWindow: async () => {},
      killPid: async (pid) => {
        killedPids.push(pid);
        alivePids = alivePids.filter((p) => p.pid !== pid);
        return true;
      },
      startDesktop: async () => {
        restarted = true;
        return { session_ready: true, pid: 9999 };
      },
      selectSession: async () => makeSession(),
      targets: async () => ({ surface: 'chrome_sites', targets: [{ id: 't1', title: 'Bookmarks', url: 'chrome://bookmarks/' }] }),
      submit: async () => ({ status: 'completed' }),
    },
  );
  assert.equal(forcedRes.ok, true);
  assert.equal(forcedRes.action_taken, 'forced_restart');
  assert.deepEqual(killedPids.sort(), [9001, 9002]);
});

test('browser-ensure --force --restart waits for stale SQLite session heartbeat to clear before restarting', async () => {
  let alivePids = [
    { pid: 5001, name: 'track-content-desktop.exe', executable_path: 'C:\\track_content\\track-content-desktop.exe' },
  ];
  let statusPollsAfterKill = 0;
  let restarted = false;
  const killedPids = [];
  const res = await ensureBrowser(
    'track-content-desktop.exe',
    { force: true, restart: true },
    {
      delay: async () => {},
      native: async (_exe, args) => {
        if (args[0] === 'desktop') {
          if (restarted) {
            return { protocol: 'track-content-desktop-live', schema_version: 1, sessions: [makeSession({ sessionId: 'win-new' })] };
          }
          if (killedPids.length) {
            statusPollsAfterKill++;
            // Simulate SQLite returning ghost killed PID for the first 2 polls after kill.
            if (statusPollsAfterKill <= 2) {
              return { protocol: 'track-content-desktop-live', schema_version: 1, sessions: [{ ...makeSession(), process_id: 5001 }] };
            }
            return { protocol: 'track-content-desktop-live', schema_version: 1, sessions: [] };
          }
          return { protocol: 'track-content-desktop-live', schema_version: 1, sessions: [{ ...makeSession(), process_id: 5001 }] };
        }
        return {
          surfaces: [
            { id: 'chrome_sites', connection_status: restarted ? 'available' : 'browser_not_running', endpoint: 'http://127.0.0.1:9225' },
          ],
        };
      },
      listProcesses: async () => alivePids,
      closeMainWindow: async () => {},
      killPid: async (pid) => {
        killedPids.push(pid);
        alivePids = [];
        return true;
      },
      startDesktop: async () => {
        restarted = true;
        return { session_ready: true, pid: 5002 };
      },
      selectSession: async () => makeSession({ sessionId: 'win-new' }),
      targets: async () => ({ surface: 'chrome_sites', targets: [{ id: 't2', title: 'Bookmarks', url: 'https://www.google.com/' }] }),
      submit: async () => ({ status: 'completed' }),
    },
  );
  assert.equal(res.ok, true);
  assert.equal(res.action_taken, 'forced_restart');
  assert.equal(res.session_id, 'win-new');
  assert.equal(statusPollsAfterKill >= 3, true);
});

test('stopTrackContentProcessesForced skips taskkill when CloseMainWindow exits cleanly', async () => {
  let checks = 0;
  let killCalled = false;
  const outcome = await stopTrackContentProcessesForced(
    [{ pid: 101, name: 'track-content-desktop.exe' }],
    {
      delay: async () => {},
      closeMainWindow: async () => {},
      listProcesses: async () => {
        checks++;
        return checks >= 1 ? [] : [{ pid: 101, name: 'track-content-desktop.exe' }];
      },
      killPid: async () => {
        killCalled = true;
        return true;
      },
    },
  );
  assert.equal(killCalled, false);
  assert.deepEqual(outcome.closed_pids, [101]);
  assert.deepEqual(outcome.forced_pids, []);
});
