import React, { useState } from 'react';
import {
  SOURCE_LANGUAGES,
  TARGET_LANGUAGES,
  type AppState,
  type AudioApp,
  type Settings,
} from '../shared';
import { api } from '../bridge';
import { Toggle } from '../components/Controls';
import { Icon } from '../components/Icons';
import { seconds, sourceLabel } from '../utils';

export function LiveView({
  state,
  apps,
  selected,
  autoSelected,
  loadingApps,
  onSelectApp,
  onRefreshApps,
  onUpdateSettings,
  onGoModels,
  run,
}: {
  state: AppState;
  apps: AudioApp[];
  selected: AudioApp | null;
  autoSelected: boolean;
  loadingApps: boolean;
  onSelectApp: (app: AudioApp) => void;
  onRefreshApps: () => Promise<void>;
  onUpdateSettings: (patch: Partial<Settings>) => void;
  onGoModels: () => void;
  run: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const s = state.settings;
  const current = state.subtitle;
  const history = state.history || [];
  const busy = state.setup.busy || state.download.busy || state.localSetup.busy;

  const copyLine = (key: string, text: string) => {
    void navigator.clipboard?.writeText(text).then(() => {
      setCopiedId(key);
      setTimeout(() => setCopiedId(old => (old === key ? null : old)), 1200);
    }).catch(() => {});
  };

  return (
    <div className="view-container">
      {!state.ready && (
        <div className="setup-banner">
          <div className="setup-banner-info">
            <span className="setup-banner-icon">
              <Icon name="alert" size={17} />
            </span>
            <div>
              <div className="setup-banner-title">
                {busy ? '正在准备本地模型环境…' : '尚需完成模型与服务配置'}
              </div>
              <div className="setup-banner-desc">
                {state.download.busy
                  ? state.download.label
                  : state.localSetup.busy
                    ? state.localSetup.label
                    : state.setup.label}
              </div>
            </div>
          </div>
          <button type="button" className="btn-primary" onClick={onGoModels}>
            前往模型与服务
            <Icon name="arrow" size={14} />
          </button>
        </div>
      )}

      <div className="view-header">
        <div>
          <h1 className="view-title">实时字幕</h1>
          <p className="view-subtitle">
            {state.running
              ? `正在监听 ${state.selectedApp?.name.replace(/\.exe$/i, '') || '应用'} · ${sourceLabel(state)} → ${TARGET_LANGUAGES[state.languages.target]}`
              : '选择正在发声的应用，即可在桌面悬浮显示双语字幕'}
          </p>
        </div>

        <div className="lang-pill">
          <select
            aria-label="源语音语言"
            className="k-select-compact"
            disabled={busy}
            value={state.languages.source}
            onChange={e =>
              void run(() =>
                api.saveLanguages({
                  ...state.languages,
                  source: e.target.value as AppState['languages']['source'],
                }),
              )
            }
          >
            {Object.entries(SOURCE_LANGUAGES).map(([code, label]) => (
              <option key={code} value={code}>
                {label}
              </option>
            ))}
          </select>
          <span className="lang-pill-arrow">
            <Icon name="arrow" size={14} />
          </span>
          <select
            aria-label="译文语言"
            className="k-select-compact"
            disabled={busy}
            value={state.languages.target}
            onChange={e =>
              void run(() =>
                api.saveLanguages({
                  ...state.languages,
                  target: e.target.value as AppState['languages']['target'],
                }),
              )
            }
          >
            {Object.entries(TARGET_LANGUAGES).map(([code, label]) => (
              <option key={code} value={code}>
                {label}
              </option>
            ))}
          </select>
        </div>
      </div>

      <div className="live-grid">
        {/* Left: Audio Source & Master Control */}
        <section className="k-card audio-panel">
          <div className="audio-panel-top">
            <div className="audio-panel-head">
              <div>
                <h2 className="k-card-title">音频来源</h2>
                <p className="k-card-sub">自动检测发声应用并默认选中，也可手动切换</p>
              </div>
              <button
                type="button"
                className="k-icon-btn"
                aria-label="刷新应用列表"
                title="刷新应用列表"
                disabled={loadingApps || state.running}
                onClick={() => void onRefreshApps()}
              >
                <Icon name="refresh" size={16} />
              </button>
            </div>

            <div className="app-list k-scroll" role="listbox" aria-label="音频应用">
              {apps.map(item => {
                const isSelected = selected?.pid === item.pid;
                return (
                  <button
                    key={item.pid}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    disabled={state.running}
                    className={'app-row-hit' + (isSelected ? ' selected' : '')}
                    onClick={() => onSelectApp(item)}
                    title={`${item.name} · PID ${item.pid}`}
                  >
                    <div className="app-row-visual">
                      <span className="app-avatar">
                        <Icon name={/chrome|edge|firefox/i.test(item.name) ? 'monitor' : 'sound'} size={17} />
                      </span>
                      <span className="app-meta">
                        <span className="app-name">{item.name.replace(/\.exe$/i, '')}</span>
                        <span className="app-sub">
                          {item.active ? '正在播放声音' : '音频会话已就绪'}
                        </span>
                      </span>
                      {isSelected && autoSelected && (
                        <span className="auto-selected-pill">自动选中</span>
                      )}
                      <span className={'activity-dot' + (item.active ? ' active' : '')} />
                    </div>
                  </button>
                );
              })}

              {!apps.length && (
                <div className="empty-apps">
                  <Icon name="sound" size={24} />
                  <span>{loadingApps ? '正在查找音频应用…' : '还没有检测到正在发声的应用'}</span>
                  <small>先在播放器或浏览器中播放声音，再点击右上角刷新</small>
                </div>
              )}
            </div>
          </div>

          <div className="audio-panel-bottom">
            <div className="input-meter">
              <span>输入电平</span>
              <div className="meter-bars">
                {Array.from({ length: 20 }, (_, i) => (
                  <i key={i} className={state.running && state.level * 20 > i ? 'lit' : ''} />
                ))}
              </div>
            </div>

            <div className="auto-record-row">
              <div>
                <div className="auto-record-title">
                  {state.running && s.autoRecord && <span className="nav-badge-dot live" />}
                  开启翻译时自动记录
                </div>
                <div className="auto-record-sub">
                  {state.running && s.autoRecord
                    ? '正在保存录音与原文对照文本'
                    : '自动保存录音 (.wav) 与双语对照文本'}
                </div>
              </div>
              <Toggle
                label="开启翻译时自动记录"
                checked={s.autoRecord}
                disabled={state.running}
                onChange={checked => onUpdateSettings({ autoRecord: checked })}
              />
            </div>

            <button
              type="button"
              className={'master-start-btn' + (state.running ? ' listening' : '')}
              disabled={!state.running && (!selected || !state.ready)}
              onClick={() =>
                void run(() => (state.running ? api.stop() : api.start(selected!)))
              }
            >
              <Icon name={state.running ? 'pause' : 'play'} size={16} />
              <span>{state.running ? '暂停监听' : '开始监听'}</span>
              <kbd>Ctrl Alt S</kbd>
            </button>

            <div className="audio-hint-row">
              <span>{state.running ? state.status : '耳机或扬声器均可，无需麦克风'}</span>
              <span className="mono">Ctrl Alt H 显隐</span>
            </div>
          </div>
        </section>

        {/* Right: Live Subtitle Stage & History */}
        <div className="live-right-col">
          <section className="k-card">
            <div className="k-card-header">
              <span className="status-pill-inline">
                <span className={'activity-dot' + (state.running ? ' active' : '')} />
                {current ? '实时字幕输出中' : '桌面字幕预览'}
              </span>
              <div className="stage-toolbar-actions">
                <button
                  type="button"
                  className={'btn-ghost' + (s.editMode ? ' active' : '')}
                  onClick={() => onUpdateSettings({ editMode: !s.editMode, overlayVisible: true })}
                >
                  <Icon name="pin" size={14} />
                  {s.editMode ? '关闭位置预览' : '预览桌面位置'}
                </button>
                <button
                  type="button"
                  className="btn-ghost"
                  onClick={() => onUpdateSettings({ overlayVisible: !s.overlayVisible })}
                >
                  <Icon name="eye" size={14} />
                  {s.overlayVisible ? '隐藏字幕' : '显示字幕'}
                </button>
              </div>
            </div>

            <div className="stage-surface stage-bg-night">
              <div className="stage-top-meta">
                <span>{state.running ? state.selectedApp?.name.replace(/\.exe$/i, '') : '桌面悬浮字幕'}</span>
                <span className={'stage-badge mono' + (current ? ' live' : '')}>
                  {current ? 'LIVE' : 'PREVIEW'}
                </span>
              </div>

              <div
                className="subtitle-preview-box"
                style={{ backgroundColor: `rgba(8, 12, 11, ${s.opacity})` }}
              >
                {(s.bilingual || current?.error) && (
                  <div
                    className="subtitle-preview-src"
                    dir="auto"
                    lang={current?.sourceLanguage}
                    style={{ fontSize: Math.max(13, Math.min(20, Math.round(s.fontSize * 0.62))) }}
                  >
                    {current?.japanese || '识别后的原文将在这里显示'}
                  </div>
                )}
                <div
                  className="subtitle-preview-tgt"
                  dir="auto"
                  lang={current?.targetLanguage}
                  style={{ fontSize: Math.min(30, Math.max(16, s.fontSize * 0.85)) }}
                >
                  {current
                    ? current.chinese || (current.error ? '暂时无法翻译，已保留原文' : '正在翻译…')
                    : '译文将在这里显示'}
                </div>
              </div>

              <span className="stage-footnote">
                {current
                  ? current.isFinal === false || current.translationPending
                    ? '实时更新中 · 暂译会自动修正'
                    : `已定稿 · 句末延迟 ${seconds(current.latencyMs)}`
                  : '按住桌面悬浮字幕框即可直接拖动'}
              </span>
            </div>
          </section>

          <section className="k-card history-card">
            <div className="k-card-header">
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <h2 className="k-card-title">本次字幕记录</h2>
                <span className="history-count-badge mono">{history.length} 条</span>
              </div>
              <span className="k-card-sub" style={{ marginTop: 0 }}>
                {state.running ? '按时间倒序展示最近识别语句' : '开始监听后记录会显示在这里'}
              </span>
            </div>

            {!history.length ? (
              <div className="empty-history">
                <span className="waveform-bars">▂ ▅ ▃ ▇ ▄ ▂ ▅</span>
                <span>开始监听后，最近的字幕会实时出现在这里。</span>
              </div>
            ) : (
              <div className="history-list k-scroll">
                {history.map(item => {
                  const rowKey = item.session + '-' + item.id;
                  const copyContent = [item.japanese, item.chinese].filter(Boolean).join('\n');
                  return (
                    <div key={rowKey} className="history-row">
                      <span className="history-time mono">
                        {new Date(item.endedAt).toLocaleTimeString('zh-CN', { hour12: false })}
                      </span>
                      <div className="history-texts">
                        <p className="history-src" lang={item.sourceLanguage}>
                          {item.japanese}
                        </p>
                        <p className="history-tgt" lang={item.targetLanguage}>
                          {item.chinese || item.error}
                        </p>
                      </div>
                      <button
                        type="button"
                        className="k-icon-btn"
                        title="复制本句"
                        aria-label="复制本句"
                        onClick={() => copyLine(rowKey, copyContent)}
                      >
                        <Icon name={copiedId === rowKey ? 'check' : 'copy'} size={14} />
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
