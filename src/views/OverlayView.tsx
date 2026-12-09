import React, { useEffect } from 'react';
import { api } from '../bridge';
import { TARGET_LANGUAGES, type AppState } from '../shared';
import { sourceLabel } from '../utils';

export function OverlayView({ state }: { state: AppState | null }) {
  useEffect(() => {
    document.documentElement.classList.add('overlay-document');
    return () => document.documentElement.classList.remove('overlay-document');
  }, []);

  useEffect(() => {
    const report = () => {
      const regions = [...document.querySelectorAll('.overlay-subtitle, .overlay-drag')].map(el => {
        const { x, y, width, height } = el.getBoundingClientRect();
        return { x, y, width, height };
      });
      void api.overlayRegions(regions).catch(() => {});
    };
    const resize = new ResizeObserver(report);
    for (const el of document.querySelectorAll('.overlay-subtitle, .overlay-drag')) {
      resize.observe(el);
    }
    report();
    window.addEventListener('resize', report);
    return () => {
      resize.disconnect();
      window.removeEventListener('resize', report);
    };
  }, [
    state?.subtitle,
    state?.settings.editMode,
    state?.settings.fontSize,
    state?.settings.width,
    state?.settings.bilingual,
  ]);

  if (!state) return null;
  const subtitle = state.subtitle;
  if (!subtitle && !state.settings.editMode) return null;

  const s = state.settings;
  const drag = {
    onPointerDown: (event: React.PointerEvent<HTMLDivElement>) => {
      if (event.button !== 0 || (event.target as Element).closest('button')) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      void api.dragOverlay('start');
    },
    onPointerMove: (event: React.PointerEvent<HTMLDivElement>) => {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        void api.dragOverlay('move');
      }
    },
    onPointerUp: (event: React.PointerEvent<HTMLDivElement>) => {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
        void api.dragOverlay('end');
      }
    },
    onPointerCancel: () => {
      void api.dragOverlay('end');
    },
  };

  return (
    <div className={'desktop-overlay' + (s.editMode ? ' editing' : '')}>
      {s.editMode && (
        <div className="overlay-drag" {...drag}>
          <span>⠿ 拖动调整桌面字幕位置</span>
          <button type="button" onClick={() => void api.updateSettings({ editMode: false })}>
            完成
          </button>
        </div>
      )}
      <div
        className="overlay-subtitle"
        {...drag}
        title="按住字幕框拖动位置"
        style={{ backgroundColor: `rgba(8, 12, 11, ${s.opacity})` }}
      >
        {subtitle && (subtitle.isFinal === false || subtitle.translationPending) && (
          <span className="overlay-live-label">实时更新</span>
        )}
        {(s.bilingual || subtitle?.error) && (
          <p
            className="source-text"
            dir="auto"
            lang={subtitle?.sourceLanguage}
            style={{
              fontSize: Math.max(16, Math.round(s.fontSize * 0.68)),
              color: s.sourceColor || '#dbe3ee',
              WebkitLineClamp: s.maxLines || 2,
            }}
          >
            {subtitle?.japanese || `${sourceLabel(state)}原文将在这里显示`}
          </p>
        )}
        <p
          dir="auto"
          lang={subtitle?.targetLanguage || state.languages.target}
          style={{
            fontSize: s.fontSize,
            color: s.targetColor || '#f8fafc',
            WebkitLineClamp: s.maxLines || 2,
          }}
        >
          {subtitle
            ? subtitle.chinese || (subtitle.error ? '翻译暂不可用' : '正在翻译…')
            : `${TARGET_LANGUAGES[state.languages.target]}字幕将在这里显示`}
        </p>
      </div>
    </div>
  );
}
