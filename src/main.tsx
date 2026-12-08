import React, { useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { api } from './bridge';
import type { AppState, AudioApp, Settings } from './shared';
import { Sidebar, type NavViewId } from './components/Sidebar';
import { Icon } from './components/Icons';
import { LiveView } from './views/LiveView';
import { AppearanceView } from './views/AppearanceView';
import { RecordingsView } from './views/RecordingsView';
import { ModelsView } from './views/ModelsView';
import { SystemView } from './views/SystemView';
import { OverlayView } from './views/OverlayView';
import './styles/tokens.css';
import './styles/app.css';
import './styles/overlay.css';

function useAppState() {
  const [state, setState] = useState<AppState | null>(null);
  useEffect(() => {
    let alive = true;
    const unsubscribe = api.onState(next => {
      if (alive) setState(next);
    });
    api.getState().then(next => {
      if (alive) setState(next);
    }).catch(() => {});
    return () => {
      alive = false;
      unsubscribe();
    };
  }, []);

  useEffect(() => {
    if (state) document.documentElement.dataset.theme = state.resolvedTheme;
  }, [state?.resolvedTheme]);

  return state;
}

function App() {
  const state = useAppState();
  const [activeView, setActiveView] = useState<NavViewId>('live');
  const [apps, setApps] = useState<AudioApp[]>([]);
  const [selected, setSelected] = useState<AudioApp | null>(null);
  const [autoSelected, setAutoSelected] = useState(false);
  const [loadingApps, setLoadingApps] = useState(false);
  const [error, setError] = useState('');
  const manualSelectRef = useRef(false);

  const run = useCallback(async (action: () => Promise<unknown>) => {
    setError('');
    try {
      await action();
    } catch (e) {
      setError(
        (e instanceof Error ? e.message : String(e)).replace(
          /^Error invoking remote method '[^']+': Error: /,
          '',
        ),
      );
    }
  }, []);

  const applyAppList = useCallback((list: AudioApp[]) => {
    setApps(list);
    setSelected(old => {
      const existing = old ? list.find(a => a.pid === old.pid) ?? null : null;
      if (manualSelectRef.current && existing) {
        return existing;
      }
      const activeApp = list.find(a => a.active);
      if (activeApp) {
        manualSelectRef.current = false;
        setAutoSelected(true);
        return activeApp;
      }
      if (existing) {
        return existing;
      }
      manualSelectRef.current = false;
      setAutoSelected(false);
      return null;
    });
  }, []);

  const refresh = useCallback(async () => {
    setLoadingApps(true);
    await run(async () => {
      const list = await api.listApps();
      applyAppList(list);
    });
    setLoadingApps(false);
  }, [run, applyAppList]);

  const handleSelectApp = useCallback((app: AudioApp) => {
    manualSelectRef.current = true;
    setAutoSelected(false);
    setSelected(app);
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Periodically auto-detect active audio apps when idle
  useEffect(() => {
    if (!state || state.running) return;
    const timer = setInterval(() => {
      void api
        .listApps()
        .then(list => applyAppList(list))
        .catch(() => {});
    }, 3000);
    return () => clearInterval(timer);
  }, [state?.running, applyAppList]);

  if (!state) return <div className="loading-screen">正在连接桌面程序…</div>;

  const updateSettings = (patch: Partial<Settings>) =>
    void run(() => api.updateSettings(patch));

  const issue = error || state.download.error || state.setup.error || state.warning;

  return (
    <div className="app-shell">
      <Sidebar
        state={state}
        activeView={activeView}
        onSelectView={setActiveView}
        onToggleTheme={theme => updateSettings({ theme })}
      />

      <main className="main-content k-scroll">
        {issue && (
          <div className="notice-bar" role="alert">
            <Icon name="alert" size={17} />
            <span className="notice-bar-text">{issue}</span>
            {error && (
              <button
                type="button"
                className="k-icon-btn"
                aria-label="关闭错误"
                onClick={() => setError('')}
              >
                <Icon name="close" size={14} />
              </button>
            )}
          </div>
        )}

        {activeView === 'live' && (
          <LiveView
            state={state}
            apps={apps}
            selected={selected}
            autoSelected={autoSelected}
            loadingApps={loadingApps}
            onSelectApp={handleSelectApp}
            onRefreshApps={refresh}
            onUpdateSettings={updateSettings}
            onGoModels={() => setActiveView('models')}
            run={run}
          />
        )}

        {activeView === 'appearance' && (
          <AppearanceView state={state} onUpdateSettings={updateSettings} run={run} />
        )}

        {activeView === 'recordings' && <RecordingsView state={state} run={run} />}

        {activeView === 'models' && (
          <ModelsView state={state} onUpdateSettings={updateSettings} run={run} />
        )}

        {activeView === 'system' && (
          <SystemView state={state} onUpdateSettings={updateSettings} run={run} />
        )}
      </main>
    </div>
  );
}

function OverlayHost() {
  const state = useAppState();
  return <OverlayView state={state} />;
}

createRoot(document.getElementById('root')!).render(
  new URLSearchParams(location.search).get('view') === 'overlay' ? <OverlayHost /> : <App />,
);
