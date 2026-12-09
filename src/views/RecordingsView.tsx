import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../bridge';
import type { AppState, RecordingSessionRecord } from '../shared';
import { Icon } from '../components/Icons';

export function RecordingsView({
  state,
  run,
}: {
  state: AppState;
  run: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const [records, setRecords] = useState<RecordingSessionRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [audioUrl, setAudioUrl] = useState<string | null>(null);
  const [audioLoading, setAudioLoading] = useState(false);
  const [notice, setNotice] = useState('');
  const audioRef = useRef<HTMLAudioElement | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    await run(async () => {
      const list = await api.listRecordings();
      setRecords(list);
      setSelectedId(old => (old && list.some(r => r.id === old) ? old : list[0]?.id ?? null));
    });
    setLoading(false);
  }, [run]);

  useEffect(() => {
    void load();
  }, [load, state.metrics.count, state.running]);

  const trimmed = query.trim().toLowerCase();

  const filteredRecords = useMemo(() => {
    if (!trimmed) return records;
    return records.filter(
      r =>
        r.appName.toLowerCase().includes(trimmed) ||
        r.startedAt.toLowerCase().includes(trimmed) ||
        r.entries.some(
          e =>
            e.source.toLowerCase().includes(trimmed) ||
            e.target.toLowerCase().includes(trimmed),
        ),
    );
  }, [records, trimmed]);

  const active = useMemo(() => {
    return filteredRecords.find(r => r.id === selectedId) || filteredRecords[0] || null;
  }, [filteredRecords, selectedId]);

  // Load WAV into in-app Blob URL whenever active session changes
  useEffect(() => {
    let alive = true;
    let createdUrl: string | null = null;
    setAudioUrl(null);
    setNotice('');
    if (!active || !active.hasAudio) return;

    setAudioLoading(true);
    void api
      .readRecordingAudio(active.id)
      .then(buf => {
        if (!alive) return;
        const blob = new Blob([buf], { type: 'audio/wav' });
        createdUrl = URL.createObjectURL(blob);
        setAudioUrl(createdUrl);
      })
      .catch(() => {})
      .finally(() => {
        if (alive) setAudioLoading(false);
      });

    return () => {
      alive = false;
      if (createdUrl) URL.revokeObjectURL(createdUrl);
    };
  }, [active?.id, active?.hasAudio]);

  const visibleEntries = useMemo(() => {
    if (!active) return [];
    if (!trimmed) return active.entries;
    const matches = active.entries.filter(
      e =>
        e.source.toLowerCase().includes(trimmed) ||
        e.target.toLowerCase().includes(trimmed),
    );
    return matches.length ? matches : active.entries;
  }, [active, trimmed]);

  const seekTo = (offsetMs: number) => {
    const el = audioRef.current;
    if (!el || !audioUrl) return;
    el.currentTime = Math.max(0, offsetMs / 1000);
    void el.play().catch(() => {});
  };

  const copyLine = (key: string, text: string) => {
    void navigator.clipboard
      ?.writeText(text)
      .then(() => {
        setCopiedId(key);
        setTimeout(() => setCopiedId(old => (old === key ? null : old)), 1200);
      })
      .catch(() => {});
  };

  const handleExportSrt = async () => {
    if (!active) return;
    await run(async () => {
      const path = await api.exportRecordingSrt(active.id);
      setNotice(`已导出双语字幕：${path}`);
    });
  };

  const handleDelete = async () => {
    if (!active) return;
    await run(async () => {
      await api.deleteRecording(active.id);
      setNotice('已删除该条历史记录');
      await load();
    });
  };

  return (
    <div className="view-container">
      <div className="view-header">
        <div>
          <h1 className="view-title">历史记录</h1>
          <p className="view-subtitle">检索历次自动保存的录音与原文/译文对照，点击句子可跳转回听</p>
        </div>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <button
            type="button"
            className="btn-secondary"
            disabled={loading}
            onClick={() => void load()}
          >
            <Icon name="refresh" size={14} />
            刷新列表
          </button>
          <button
            type="button"
            className="btn-accent-soft"
            onClick={() => void run(() => api.openRecordingPath())}
          >
            <Icon name="folder" size={14} />
            打开记录目录
          </button>
        </div>
      </div>

      {/* Search bar */}
      <div className="search-bar">
        <Icon name="search" size={15} />
        <input
          type="search"
          aria-label="搜索历史记录"
          placeholder="输入关键词查找原文、译文或应用名称…"
          value={query}
          onChange={e => setQuery(e.target.value)}
        />
        {query && (
          <button
            type="button"
            className="k-icon-btn"
            aria-label="清空搜索"
            onClick={() => setQuery('')}
          >
            <Icon name="close" size={14} />
          </button>
        )}
      </div>

      <div className="recordings-grid">
        {/* Left: Session list */}
        <section className="k-card recordings-list-card">
          <div className="k-card-header">
            <h2 className="k-card-title">已保存会话</h2>
            <span className="history-count-badge mono">{filteredRecords.length} 次</span>
          </div>

          <div className="recordings-list k-scroll">
            {filteredRecords.map(rec => {
              const isSelected = active?.id === rec.id;
              return (
                <button
                  key={rec.id}
                  type="button"
                  className={'app-row-hit' + (isSelected ? ' selected' : '')}
                  onClick={() => setSelectedId(rec.id)}
                >
                  <div className="app-row-visual">
                    <span className="app-avatar">
                      <Icon name="archive" size={16} />
                    </span>
                    <span className="app-meta">
                      <span className="app-name">{rec.appName.replace(/\.exe$/i, '')}</span>
                      <span className="app-sub mono">{rec.startedAt}</span>
                    </span>
                    <span className="history-count-badge mono">{rec.entries.length} 句</span>
                  </div>
                </button>
              );
            })}

            {!filteredRecords.length && (
              <div className="empty-history">
                <span>{trimmed ? '没有找到匹配的记录' : '还没有保存的监听记录'}</span>
                <span className="k-card-sub">
                  {trimmed ? '试试换个关键词' : '开启“自动记录”后开始监听，录音与双语对照会自动保存在这里'}
                </span>
              </div>
            )}
          </div>
        </section>

        {/* Right: Bilingual transcript & in-app audio player */}
        <section className="k-card recordings-detail-card">
          {active ? (
            <>
              <div className="k-card-header" style={{ flexWrap: 'wrap' }}>
                <div>
                  <h2 className="k-card-title">{active.appName.replace(/\.exe$/i, '')}</h2>
                  <p className="k-card-sub mono">
                    {active.startedAt} · {active.sourceLang} → {active.targetLang}
                  </p>
                </div>
                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => void handleExportSrt()}
                  >
                    导出 SRT
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => void run(() => api.openRecordingPath(active.markdownPath))}
                  >
                    打开对照文本
                  </button>
                  <button
                    type="button"
                    className="btn-ghost"
                    onClick={() => void run(() => api.openRecordingPath(active.dirPath))}
                  >
                    <Icon name="folder" size={14} />
                    目录
                  </button>
                  <button
                    type="button"
                    className="btn-ghost danger-text"
                    onClick={() => void handleDelete()}
                  >
                    删除
                  </button>
                </div>
              </div>

              {active.hasAudio && (
                <div className="audio-player-bar">
                  {audioLoading ? (
                    <span className="k-card-sub">正在加载录音…</span>
                  ) : audioUrl ? (
                    <>
                      <audio ref={audioRef} controls src={audioUrl} className="inline-audio" />
                      <span className="k-card-sub" style={{ marginTop: 0 }}>
                        点击下方任意句子可跳至对应时间点回听
                      </span>
                    </>
                  ) : (
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => void run(() => api.openRecordingPath(active.audioPath))}
                    >
                      <Icon name="play" size={13} />
                      使用系统播放器打开录音
                    </button>
                  )}
                </div>
              )}

              {notice && (
                <div className="inline-notice">{notice}</div>
              )}

              <div className="recordings-entries k-scroll">
                {!visibleEntries.length ? (
                  <div className="empty-history">
                    <span>本次会话暂无定稿字幕</span>
                  </div>
                ) : (
                  visibleEntries.map(item => {
                    const rowKey = `${active.id}-${item.id}`;
                    const copyContent = `${item.source}\n${item.target}`;
                    return (
                      <div key={rowKey} className="history-row">
                        <button
                          type="button"
                          className="history-time-btn mono"
                          title={audioUrl ? '点击跳转至该句录音' : item.time}
                          onClick={() => seekTo(item.offsetMs || 0)}
                        >
                          {item.time}
                        </button>
                        <div
                          className={'history-texts' + (audioUrl ? ' clickable-entry' : '')}
                          onClick={() => audioUrl && seekTo(item.offsetMs || 0)}
                        >
                          <p className="history-src" lang={item.sourceLanguage}>
                            {item.source}
                          </p>
                          <p className="history-tgt" lang={item.targetLanguage}>
                            {item.target}
                          </p>
                        </div>
                        <button
                          type="button"
                          className="k-icon-btn"
                          title="复制原文与译文"
                          aria-label="复制原文与译文"
                          onClick={() => copyLine(rowKey, copyContent)}
                        >
                          <Icon name={copiedId === rowKey ? 'check' : 'copy'} size={14} />
                        </button>
                      </div>
                    );
                  })
                )}
              </div>
            </>
          ) : (
            <div className="empty-history" style={{ minHeight: 320 }}>
              <Icon name="archive" size={26} />
              <span>选择左侧会话即可回听录音与查看原文/译文对照</span>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
