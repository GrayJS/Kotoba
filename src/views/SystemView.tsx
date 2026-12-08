import React from 'react';
import type { AppState, Settings } from '../shared';
import { api } from '../bridge';
import { Icon } from '../components/Icons';
import { seconds } from '../utils';

export function SystemView({
  state,
  onUpdateSettings,
  run,
}: {
  state: AppState;
  onUpdateSettings: (patch: Partial<Settings>) => void;
  run: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const s = state.settings;
  const m = state.metrics;

  return (
    <div className="view-container">
      <div className="view-header">
        <div>
          <h1 className="view-title">系统与诊断</h1>
          <p className="view-subtitle">界面主题、全局快捷键、会话延迟指标、本地目录与版本更新</p>
        </div>
      </div>

      {/* Session Latency Metrics */}
      <section className="k-card k-card-padded">
        <h2 className="k-card-title">本次会话延迟指标</h2>
        <div className="metrics-grid">
          <div className="metric-tile">
            <div className="metric-label">原文首字</div>
            <div className="metric-value mono">{seconds(m.firstTextMs || 0)}</div>
          </div>
          <div className="metric-tile">
            <div className="metric-label">译文首字</div>
            <div className="metric-value mono">{seconds(m.firstChineseMs || 0)}</div>
          </div>
          <div className="metric-tile">
            <div className="metric-label">句末 P95</div>
            <div className="metric-value mono">{seconds(m.p95)}</div>
          </div>
          <div className="metric-tile">
            <div className="metric-label">已定稿</div>
            <div className="metric-value mono">{m.count}</div>
          </div>
          <div className="metric-tile">
            <div className="metric-label">跳过</div>
            <div className="metric-value mono">{m.dropped}</div>
          </div>
        </div>
      </section>

      <div className="system-two-col">
        {/* Theme & Shortcuts */}
        <section className="k-card k-card-padded">
          <h2 className="k-card-title" style={{ marginBottom: 10 }}>
            外观与快捷键
          </h2>

          <div className="pref-row">
            <span className="k-card-sub" style={{ marginTop: 0, color: 'var(--k-text-secondary)' }}>
              界面主题
            </span>
            <select
              aria-label="主题"
              className="k-select"
              style={{ width: 'auto', minWidth: 120 }}
              value={s.theme}
              onChange={e => onUpdateSettings({ theme: e.target.value as Settings['theme'] })}
            >
              <option value="system">跟随系统</option>
              <option value="light">浅色</option>
              <option value="dark">深色</option>
            </select>
          </div>

          <div className="pref-row">
            <span className="k-card-sub" style={{ marginTop: 0, color: 'var(--k-text-secondary)' }}>
              开始 / 暂停监听
            </span>
            <kbd className="shortcut-kbd">Ctrl + Alt + S</kbd>
          </div>

          <div className="pref-row">
            <span className="k-card-sub" style={{ marginTop: 0, color: 'var(--k-text-secondary)' }}>
              显示 / 隐藏桌面字幕
            </span>
            <kbd className="shortcut-kbd">Ctrl + Alt + H</kbd>
          </div>
        </section>

        {/* Files & Updates */}
        <section className="k-card k-card-padded" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <h2 className="k-card-title">文件目录与版本更新</h2>

          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
            <button
              type="button"
              className="btn-secondary"
              onClick={() => void run(() => api.openConfig())}
            >
              <Icon name="settings" size={14} />
              打开配置
            </button>
            <button
              type="button"
              className="btn-secondary"
              onClick={() => void run(() => api.openModels())}
            >
              <Icon name="folder" size={14} />
              模型目录
            </button>
          </div>

          <div className="config-path-box mono" title={state.configPath}>
            {state.configPath}
          </div>

          <section aria-label="版本与更新" className="update-row">
            <div>
              <div className="mono" style={{ fontWeight: 600, fontSize: 13 }}>
                v{state.update.currentVersion}
              </div>
              <p
                role="status"
                className={state.update.status === 'error' ? 'error-text' : 'k-card-sub'}
                style={{ marginTop: 3 }}
              >
                {state.update.message}
              </p>
              {state.update.status === 'available' && (
                <div className="update-links">
                  <button
                    type="button"
                    className="btn-accent-soft"
                    onClick={() => void run(() => api.openUpdate('release'))}
                  >
                    查看发布页
                  </button>
                  {state.update.downloadUrl && (
                    <button
                      type="button"
                      className="btn-primary"
                      onClick={() => void run(() => api.openUpdate('download'))}
                    >
                      下载安装包
                    </button>
                  )}
                </div>
              )}
            </div>

            <button
              type="button"
              className="btn-accent-soft"
              disabled={state.update.status === 'checking'}
              onClick={() => void run(() => api.checkUpdates())}
            >
              {state.update.status === 'checking'
                ? '正在检查更新…'
                : state.update.status === 'error'
                  ? '重试检查更新'
                  : '检查更新'}
            </button>
          </section>
        </section>
      </div>
    </div>
  );
}
