import React, { useRef } from 'react';
import type { AppState, Settings } from '../shared';
import { Icon, type IconName } from './Icons';
import { BrandLogo } from './BrandLogo';

export type NavViewId = 'live' | 'appearance' | 'recordings' | 'models' | 'system';
export type NavGroupId = 'work' | 'config';

interface NavEntry {
  id: NavViewId;
  group: NavGroupId;
  index: number;
  label: string;
  icon: IconName;
}

const WORK_ITEMS: NavEntry[] = [
  { id: 'live', group: 'work', index: 0, label: '实时字幕', icon: 'mic' },
  { id: 'appearance', group: 'work', index: 1, label: '字幕外观', icon: 'subtitles' },
  { id: 'recordings', group: 'work', index: 2, label: '历史记录', icon: 'archive' },
];

const CONFIG_ITEMS: NavEntry[] = [
  { id: 'models', group: 'config', index: 0, label: '模型与服务', icon: 'cpu' },
  { id: 'system', group: 'config', index: 1, label: '系统与诊断', icon: 'settings' },
];

export function Sidebar({
  state,
  activeView,
  onSelectView,
  onToggleTheme,
}: {
  state: AppState;
  activeView: NavViewId;
  onSelectView: (view: NavViewId) => void;
  onToggleTheme: (next: Settings['theme']) => void;
}) {
  const prevGroupRef = useRef<NavGroupId>('work');
  const activeEntry = [...WORK_ITEMS, ...CONFIG_ITEMS].find(i => i.id === activeView) || WORK_ITEMS[0];
  const crossGroup = prevGroupRef.current !== activeEntry.group;
  prevGroupRef.current = activeEntry.group;

  const needsSetup = !state.ready;
  const busy = state.setup.busy || state.download.busy || state.localSetup.busy;

  const statusText = state.running
    ? '正在监听字幕'
    : state.ready
      ? '模型已就绪'
      : state.download.busy
        ? '识别模型下载中'
        : state.localSetup.busy
          ? '本机环境准备中'
          : state.setup.busy
            ? '正在检查连接'
            : '等待配置模型';

  const nextTheme: Settings['theme'] = state.resolvedTheme === 'dark' ? 'light' : 'dark';

  const renderGroup = (title: string, groupId: NavGroupId, items: NavEntry[]) => {
    const isGroupActive = activeEntry.group === groupId;
    const indicatorY = isGroupActive ? activeEntry.index * 40 : 0;

    return (
      <div className="nav-group-section">
        <div className="nav-group-label">{title}</div>
        <nav className="nav-group" aria-label={title}>
          <div
            className={
              'nav-indicator' +
              (isGroupActive ? ' visible' : '') +
              (crossGroup && isGroupActive ? ' no-slide' : '')
            }
            style={{ transform: `translateY(${indicatorY}px)` }}
          />
          {items.map(item => {
            const active = item.id === activeView;
            return (
              <button
                key={item.id}
                type="button"
                className={'nav-item' + (active ? ' active' : '')}
                aria-current={active ? 'page' : undefined}
                onClick={() => onSelectView(item.id)}
              >
                <Icon name={item.icon} size={16} />
                <span className="nav-item-label">{item.label}</span>
                {item.id === 'live' && state.running && <span className="nav-badge-dot live" />}
                {item.id === 'models' && needsSetup && !busy && <span className="nav-badge-dot warn" />}
              </button>
            );
          })}
        </nav>
      </div>
    );
  };

  return (
    <aside className="nav-rail k-scroll">
      <div className="nav-rail-top">
        <div className="brand-lockup">
          <BrandLogo size={36} />
          <div>
            <div className="brand-name">
              随译 <span className="brand-dot">LiveSub</span>
            </div>
            <div className="brand-sub">本地实时双语字幕</div>
          </div>
        </div>

        {renderGroup('工作台', 'work', WORK_ITEMS)}
        <div className="nav-divider" />
        {renderGroup('配置与系统', 'config', CONFIG_ITEMS)}
      </div>

      <div className="nav-rail-bottom">
        <button
          type="button"
          className="status-mini-card"
          onClick={() => onSelectView('models')}
          title="查看模型与服务状态"
        >
          <div className="status-mini-top">
            <span className={'status-mini-label' + (needsSetup && !busy ? ' warn' : '')}>
              {busy ? <span className="spinner" /> : <span className="status-mini-dot" />}
              {statusText}
            </span>
            <span className="status-mini-device mono">{state.settings.device.toUpperCase()}</span>
          </div>
          <div className="status-mini-sub">
            {state.settings.autoRecord
              ? '自动保存录音与双语对照'
              : state.service.local
                ? '本机处理 · 音频与字幕不落盘'
                : '语音本机识别 · 文字发送至远端'}
          </div>
        </button>

        <div className="rail-footer-row">
          <span className="mono">v{state.update.currentVersion}</span>
          <button
            type="button"
            className="rail-theme-btn"
            onClick={() => onToggleTheme(nextTheme)}
          >
            {state.resolvedTheme === 'dark' ? '切换浅色' : '切换深色'}
          </button>
        </div>
      </div>
    </aside>
  );
}
