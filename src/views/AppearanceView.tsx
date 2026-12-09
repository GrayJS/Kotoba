import React, { useState } from 'react';
import { api } from '../bridge';
import type { AppState, Settings } from '../shared';
import { Toggle } from '../components/Controls';
import { Icon } from '../components/Icons';

type StageBg = 'stage-bg-night' | 'stage-bg-wallpaper' | 'stage-bg-light-web';

export function AppearanceView({
  state,
  onUpdateSettings,
  run,
}: {
  state: AppState;
  onUpdateSettings: (patch: Partial<Settings>) => void;
  run: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const [stageBg, setStageBg] = useState<StageBg>('stage-bg-night');
  const s = state.settings;
  const current = state.subtitle;

  return (
    <div className="view-container">
      <div className="view-header">
        <div>
          <h1 className="view-title">字幕外观</h1>
          <p className="view-subtitle">实时调整桌面悬浮字幕的字号、透明度、颜色、行数与位置锁定</p>
        </div>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <button
            type="button"
            className={s.editMode ? 'btn-accent-soft' : 'btn-secondary'}
            disabled={s.locked}
            onClick={() => onUpdateSettings({ editMode: !s.editMode, overlayVisible: true })}
          >
            <Icon name="pin" size={14} />
            {s.editMode ? '关闭位置预览' : '预览桌面位置'}
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => void run(() => api.resetPosition())}
          >
            重置位置
          </button>
        </div>
      </div>

      {/* WYSIWYG Preview Stage */}
      <section className="k-card">
        <div className="k-card-header">
          <span className="k-card-sub" style={{ marginTop: 0 }}>
            实时效果预览（字幕配色独立于主界面深浅主题）
          </span>
          <div className="segmented" aria-label="预览背景">
            <button
              type="button"
              className={stageBg === 'stage-bg-night' ? 'chosen' : ''}
              onClick={() => setStageBg('stage-bg-night')}
            >
              暗色视频
            </button>
            <button
              type="button"
              className={stageBg === 'stage-bg-wallpaper' ? 'chosen' : ''}
              onClick={() => setStageBg('stage-bg-wallpaper')}
            >
              桌面壁纸
            </button>
            <button
              type="button"
              className={stageBg === 'stage-bg-light-web' ? 'chosen' : ''}
              onClick={() => setStageBg('stage-bg-light-web')}
            >
              浅色网页
            </button>
          </div>
        </div>

        <div className={`stage-surface ${stageBg}`} style={{ minHeight: 220 }}>
          <div
            className="subtitle-preview-box"
            style={{ backgroundColor: `rgba(8, 12, 11, ${s.opacity})` }}
          >
            {s.bilingual && (
              <div
                className="subtitle-preview-src"
                dir="auto"
                style={{
                  fontSize: Math.max(14, Math.round(s.fontSize * 0.65)),
                  color: s.sourceColor || '#dbe3ee',
                }}
              >
                {current?.japanese || '今日は少し涼しくなって、歩きやすいですね。'}
              </div>
            )}
            <div
              className="subtitle-preview-tgt"
              dir="auto"
              style={{
                fontSize: s.fontSize,
                color: s.targetColor || '#f8fafc',
              }}
            >
              {current?.chinese || '今天稍微凉快了一些，很适合散步呢。'}
            </div>
          </div>
        </div>
      </section>

      <div className="appearance-grid">
        <section className="k-card k-card-padded">
          <h2 className="k-card-title">尺寸、背景与颜色</h2>
          <div className="sliders-stack">
            <label className="slider-field">
              <span className="slider-label-row">
                <span>译文字号</span>
                <b className="mono">{s.fontSize} px</b>
              </span>
              <input
                aria-label="译文字号"
                className="k-range"
                type="range"
                min="16"
                max="52"
                value={s.fontSize}
                onChange={e => onUpdateSettings({ fontSize: +e.target.value })}
              />
            </label>

            <label className="slider-field">
              <span className="slider-label-row">
                <span>背景不透明度</span>
                <b className="mono">{Math.round(s.opacity * 100)} %</b>
              </span>
              <input
                aria-label="背景透明度"
                className="k-range"
                type="range"
                min="0"
                max="100"
                value={Math.round(s.opacity * 100)}
                onChange={e => onUpdateSettings({ opacity: +e.target.value / 100 })}
              />
            </label>

            <label className="slider-field">
              <span className="slider-label-row">
                <span>字幕最大宽度</span>
                <b className="mono">{s.width} px</b>
              </span>
              <input
                aria-label="字幕宽度"
                className="k-range"
                type="range"
                min="400"
                max="1800"
                step="20"
                value={s.width}
                onChange={e => onUpdateSettings({ width: +e.target.value })}
              />
            </label>

            <div className="color-pickers-row">
              <label className="color-chip">
                <span>原文颜色</span>
                <input
                  type="color"
                  aria-label="原文颜色"
                  value={s.sourceColor || '#dbe3ee'}
                  onChange={e => onUpdateSettings({ sourceColor: e.target.value })}
                />
              </label>
              <label className="color-chip">
                <span>译文颜色</span>
                <input
                  type="color"
                  aria-label="译文颜色"
                  value={s.targetColor || '#f8fafc'}
                  onChange={e => onUpdateSettings({ targetColor: e.target.value })}
                />
              </label>
              <button
                type="button"
                className="btn-ghost"
                onClick={() =>
                  onUpdateSettings({ sourceColor: '#dbe3ee', targetColor: '#f8fafc', maxLines: 2 })
                }
              >
                恢复默认色
              </button>
            </div>
          </div>
        </section>

        <section className="k-card k-card-padded" style={{ display: 'flex', flexDirection: 'column' }}>
          <h2 className="k-card-title">显示与防误触</h2>

          <div className="switch-row">
            <div>
              <div className="switch-title">双语字幕</div>
              <div className="switch-desc">在译文上方同时显示识别出的原文</div>
            </div>
            <Toggle
              label="双语字幕"
              checked={s.bilingual}
              onChange={checked => onUpdateSettings({ bilingual: checked })}
            />
          </div>

          <div className="switch-row">
            <div>
              <div className="switch-title">边听边显示</div>
              <div className="switch-desc">
                {state.running ? '暂停监听后可切换模式' : '先显示临时字幕，说完后自动修正定稿'}
              </div>
            </div>
            <Toggle
              label="边听边显示"
              checked={s.liveSubtitles}
              disabled={state.running}
              onChange={checked => onUpdateSettings({ liveSubtitles: checked })}
            />
          </div>

          <div className="switch-row">
            <div>
              <div className="switch-title">锁定字幕位置（完全穿透）</div>
              <div className="switch-desc">开启后悬浮窗完全忽略鼠标，看全屏视频/游戏不误拖</div>
            </div>
            <Toggle
              label="锁定字幕位置"
              checked={s.locked}
              onChange={checked => onUpdateSettings({ locked: checked })}
            />
          </div>

          <div className="switch-row">
            <div>
              <div className="switch-title">单栏最多显示行数</div>
              <div className="switch-desc">控制原文与译文各自最多保留的行数</div>
            </div>
            <div className="segmented" aria-label="最多显示行数">
              {[1, 2, 3].map(n => (
                <button
                  key={n}
                  type="button"
                  className={(s.maxLines || 2) === n ? 'chosen' : ''}
                  onClick={() => onUpdateSettings({ maxLines: n })}
                >
                  {n} 行
                </button>
              ))}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
