import React, { useEffect, useState } from 'react';
import type { AppState, ServiceSettings, Settings } from '../shared';
import { api } from '../bridge';
import { Icon } from '../components/Icons';
import { bytes } from '../utils';

function LocalSetupCard({
  state,
  run,
}: {
  state: AppState;
  run: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const setup = state.localSetup;
  const blocked = state.running || state.setup.busy || state.download.busy || setup.busy;

  return (
    <section
      className="local-setup-box"
      aria-label="本机翻译环境"
    >
      <div className="local-setup-top">
        <div>
          <div className="k-card-title" style={{ fontSize: 13.5 }}>
            {setup.status === 'custom' ? '翻译服务' : 'Ollama + Index 本机翻译'}
          </div>
          <p className="k-card-sub" role="status">
            {setup.label}
          </p>
        </div>
        {setup.status === 'ready' && <span className="status-chip">已准备</span>}
        {setup.status === 'installing' && (
          <span className="status-chip">
            <span className="spinner" />
            准备中
          </span>
        )}
      </div>

      {setup.error && (
        <p className="error-text" role="alert">
          {setup.error}
        </p>
      )}

      {setup.busy && (
        <div className="progress-wrap">
          <progress aria-label="本机环境安装进度" max="100" value={setup.percent} />
          <span>
            {setup.percent === undefined ? '正在处理，请稍候…' : `${setup.percent}%`}
            {setup.completedBytes !== undefined && setup.totalBytes
              ? ` · ${bytes(setup.completedBytes)} / ${bytes(setup.totalBytes)}`
              : ''}
          </span>
        </div>
      )}

      <div className="local-setup-actions">
        {setup.eligible && setup.status !== 'ready' && (
          <button
            type="button"
            className="btn-primary"
            disabled={blocked}
            onClick={() => void run(() => api.prepareLocalSetup())}
          >
            {setup.busy
              ? '正在准备…'
              : setup.status === 'error'
                ? '重试一键安装并自动配置'
                : setup.hasRuntime
                  ? '一键准备 Index 并自动配置'
                  : '一键安装 Ollama + Index 并自动配置'}
          </button>
        )}
        <button
          type="button"
          className="btn-secondary"
          disabled={setup.busy || state.setup.busy || state.download.busy}
          onClick={() => void run(() => api.detectLocalSetup())}
        >
          重新检测本机环境
        </button>
        {setup.busy && ['runtime-download', 'model-pull'].includes(setup.stage) && (
          <button
            type="button"
            className="btn-ghost"
            onClick={() => void run(() => api.cancelLocalSetup())}
          >
            取消下载
          </button>
        )}
      </div>

      {setup.eligible && setup.status !== 'ready' && !setup.busy && (
        <p className="k-card-sub" style={{ marginTop: 2 }}>
          按需下载官方 Ollama 安装包与 Index 模型，已有组件会自动复用。完成后自动配置本机地址与模型。
        </p>
      )}
    </section>
  );
}

export function ModelsView({
  state,
  onUpdateSettings,
  run,
}: {
  state: AppState;
  onUpdateSettings: (patch: Partial<Settings>) => void;
  run: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const [draft, setDraft] = useState<ServiceSettings>(() => structuredClone(state.service));
  const [apiKey, setApiKey] = useState('');
  const [clearKey, setClearKey] = useState(false);
  const [saved, setSaved] = useState(false);
  const [termSrc, setTermSrc] = useState('');
  const [termTgt, setTermTgt] = useState('');

  const busy = state.setup.busy || state.download.busy || state.localSetup.busy;
  const provider = draft.provider;
  const active = provider === 'ollama' ? draft.ollama : draft.compatible;

  useEffect(() => {
    setDraft(structuredClone(state.service));
  }, [JSON.stringify(state.service)]);

  const patch = (value: Partial<ServiceSettings['ollama']>) => {
    setSaved(false);
    setDraft(old => ({
      ...old,
      [provider === 'ollama' ? 'ollama' : 'compatible']: { ...active, ...value },
    }));
  };

  return (
    <div className="view-container">
      <div className="view-header">
        <div>
          <h1 className="view-title">模型与服务</h1>
          <p className="view-subtitle">统一管理语音识别与翻译引擎，两步就绪后即可开始监听</p>
        </div>
        <button
          type="button"
          className="btn-accent-soft"
          disabled={busy}
          onClick={() => void run(() => api.checkDevice())}
        >
          {state.setup.busy ? <span className="spinner" /> : <Icon name={state.ready ? 'check' : 'refresh'} size={15} />}
          {state.setup.busy ? '检查中…' : '重新检查连接'}
        </button>
      </div>

      {/* Step 1: Whisper ASR */}
      <section className="k-card k-card-padded">
        <div className="step-card-head">
          <div className="step-card-title-group">
            <span className="step-num-badge mono">01</span>
            <div>
              <h2 className="k-card-title">语音识别引擎 · Whisper large-v3-turbo</h2>
              <p className="k-card-sub">本地多语言语音转文字，音频全程不离开本机</p>
            </div>
          </div>
          <span className={'status-chip' + (state.ready ? '' : ' warn')}>
            {state.setup.busy && <span className="spinner" />}
            {state.setup.label}
          </span>
        </div>

        <div className="step-card-body">
          <div className="step-controls-row">
            <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
              <span className="k-card-sub" style={{ marginTop: 0 }}>
                计算设备
              </span>
              <div className="segmented" aria-label="识别计算设备">
                <button
                  type="button"
                  disabled={busy}
                  className={state.settings.device === 'cuda' ? 'chosen' : ''}
                  onClick={() => onUpdateSettings({ device: 'cuda' })}
                >
                  GPU 加速
                </button>
                <button
                  type="button"
                  disabled={busy}
                  className={state.settings.device === 'cpu' ? 'chosen' : ''}
                  onClick={() => onUpdateSettings({ device: 'cpu' })}
                >
                  CPU
                </button>
              </div>
            </div>

            <button
              type="button"
              className={state.download.prepared ? 'btn-secondary' : 'btn-primary'}
              disabled={busy || state.running}
              onClick={() => void run(() => api.downloadModel())}
            >
              {state.download.busy
                ? '识别模型下载中…'
                : state.download.prepared
                  ? '识别模型已准备 · 检查'
                  : state.download.error
                    ? '重试下载识别模型'
                    : '一键下载识别模型'}
            </button>
          </div>

          <div
            className={state.download.error ? 'error-text' : 'k-card-sub'}
            role="status"
            style={{ marginTop: 0 }}
          >
            {state.download.label}
          </div>

          {state.download.busy && state.download.percent !== undefined && (
            <div className="progress-wrap">
              <progress max="100" value={state.download.percent} />
              <span>当前文件 / 阶段 {state.download.percent}%</span>
            </div>
          )}
        </div>
      </section>

      {/* Step 2: Translation Service */}
      <section className="k-card k-card-padded">
        <div className="step-card-head">
          <div className="step-card-title-group">
            <span className="step-num-badge mono">02</span>
            <div>
              <h2 className="k-card-title">翻译服务引擎</h2>
              <p className="k-card-sub">
                {state.service.provider === 'ollama' ? 'Ollama' : '兼容 API'} ·{' '}
                {state.service.local ? '本机服务' : '远端服务'}
              </p>
            </div>
          </div>

          <div className="segmented">
            <button
              type="button"
              disabled={busy}
              className={provider === 'ollama' ? 'chosen' : ''}
              onClick={() => {
                setDraft(old => ({ ...old, provider: 'ollama' }));
                setApiKey('');
                setClearKey(false);
                setSaved(false);
              }}
            >
              本机 Ollama
            </button>
            <button
              type="button"
              disabled={busy}
              className={provider === 'compatible' ? 'chosen' : ''}
              onClick={() => {
                setDraft(old => ({ ...old, provider: 'compatible' }));
                setApiKey('');
                setClearKey(false);
                setSaved(false);
              }}
            >
              在线 / 兼容 API
            </button>
          </div>
        </div>

        <div className="step-card-body">
          <details className="service-panel" open>
            <summary>
              模型服务设置（{provider === 'ollama' ? 'Ollama 参数与本机环境' : '兼容 API 参数'}）
            </summary>
            <div className="service-panel-content" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              <LocalSetupCard state={state} run={run} />

              <form
                onSubmit={e => {
                  e.preventDefault();
                  void run(async () => {
                    await api.saveService({
                      ...draft,
                      apiKey: apiKey || undefined,
                      clearKey,
                    });
                    setApiKey('');
                    setClearKey(false);
                    setSaved(true);
                  });
                }}
              >
                <fieldset className="form-fieldset" disabled={busy}>
                  <div className="form-grid">
                    <label className="form-field">
                      <span>翻译服务</span>
                      <select
                        aria-label="翻译服务"
                        className="k-select"
                        value={provider}
                        onChange={e => {
                          setDraft(old => ({
                            ...old,
                            provider: e.target.value as ServiceSettings['provider'],
                          }));
                          setApiKey('');
                          setClearKey(false);
                          setSaved(false);
                        }}
                      >
                        <option value="ollama">Ollama</option>
                        <option value="compatible">在线 / 本机兼容 API</option>
                      </select>
                    </label>

                    <label className="form-field">
                      <span>服务地址</span>
                      <input
                        aria-label="服务地址"
                        className="k-input mono"
                        type="url"
                        required
                        value={active.baseUrl}
                        onChange={e => patch({ baseUrl: e.target.value })}
                        spellCheck={false}
                      />
                    </label>

                    <label className="form-field">
                      <span>模型名称</span>
                      <input
                        aria-label="模型名称"
                        className="k-input mono"
                        required
                        value={active.model}
                        onChange={e => patch({ model: e.target.value })}
                        spellCheck={false}
                      />
                    </label>

                    <label className="form-field">
                      <span>翻译超时（毫秒）</span>
                      <input
                        aria-label="翻译超时"
                        className="k-input mono"
                        type="number"
                        min="1000"
                        max="120000"
                        step="1000"
                        value={active.timeoutMs}
                        onChange={e => patch({ timeoutMs: +e.target.value })}
                      />
                    </label>

                    {provider === 'ollama' ? (
                      <label className="form-field">
                        <span>模型驻留时间</span>
                        <input
                          aria-label="模型驻留时间"
                          className="k-input mono"
                          value={draft.ollama.keepAlive}
                          onChange={e => patch({ keepAlive: e.target.value })}
                        />
                      </label>
                    ) : (
                      <>
                        <label className="form-field">
                          <span>API 密钥（可选）</span>
                          <input
                            aria-label="API 密钥"
                            className="k-input mono"
                            type="password"
                            autoComplete="off"
                            value={apiKey}
                            placeholder={
                              state.service.hasKey &&
                              active.baseUrl === state.service.compatible.baseUrl
                                ? '已加密保存；留空保留'
                                : '服务要求时填写'
                            }
                            onChange={e => {
                              setApiKey(e.target.value);
                              setClearKey(false);
                            }}
                          />
                        </label>
                        <label className="checkbox-field">
                          <input
                            type="checkbox"
                            checked={clearKey}
                            onChange={e => {
                              setClearKey(e.target.checked);
                              setApiKey('');
                            }}
                          />
                          清除该地址已保存的密钥
                        </label>
                      </>
                    )}
                  </div>

                  <p className="form-note">
                    {provider === 'ollama'
                      ? '默认本机地址 http://127.0.0.1:11434。默认本机环境可在上方一键安装并自动配置；自定义服务和模型会保留。远程地址会接收识别后的文字。'
                      : '填写兼容 Chat Completions 的 API 前缀（通常以 /v1 结尾），程序追加 /chat/completions。远端服务会接收原文与最近两句上下文；音频仍在本机识别。密钥仅在本机加密保存。'}
                  </p>

                  <div className="form-actions">
                    <button className="btn-primary" type="submit">
                      保存服务配置
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => void run(() => api.checkDevice())}
                    >
                      检查已保存的连接
                    </button>
                    <span className="form-status" role="status">
                      {saved ? '已保存，请检查连接' : state.running ? '保存会暂停当前监听' : ''}
                    </span>
                  </div>
                </fieldset>
              </form>
            </div>
          </details>
        </div>
      </section>

      {/* Step 3: Custom Glossary */}
      <section className="k-card k-card-padded">
        <div className="step-card-head">
          <div className="step-card-title-group">
            <span className="step-num-badge mono">03</span>
            <div>
              <h2 className="k-card-title">自定义术语与人名词典</h2>
              <p className="k-card-sub">
                专有名词、角色名或行业术语会自动注入翻译提示词，减少翻错（当前 {state.glossary.length} 条）
              </p>
            </div>
          </div>
        </div>

        <div className="step-card-body">
          <form
            className="glossary-add-row"
            onSubmit={e => {
              e.preventDefault();
              const s = termSrc.trim();
              const t = termTgt.trim();
              if (!s || !t) return;
              const next = [...state.glossary.filter(g => g.source !== s), { source: s, target: t }];
              void run(async () => {
                await api.saveGlossary(next);
                setTermSrc('');
                setTermTgt('');
              });
            }}
          >
            <input
              type="text"
              className="k-input"
              aria-label="原文词条"
              placeholder="原文词条（如：シド / Tauri）"
              value={termSrc}
              onChange={e => setTermSrc(e.target.value)}
            />
            <span className="lang-pill-arrow">
              <Icon name="arrow" size={14} />
            </span>
            <input
              type="text"
              className="k-input"
              aria-label="固定译法"
              placeholder="固定译法（如：希德 / Tauri）"
              value={termTgt}
              onChange={e => setTermTgt(e.target.value)}
            />
            <button type="submit" className="btn-primary" disabled={!termSrc.trim() || !termTgt.trim()}>
              添加词条
            </button>
          </form>

          {state.glossary.length > 0 && (
            <div className="glossary-chips">
              {state.glossary.map(item => (
                <span key={item.source} className="glossary-chip">
                  <span>{item.source}</span>
                  <span style={{ color: 'var(--k-text-muted)' }}>→</span>
                  <b>{item.target}</b>
                  <button
                    type="button"
                    aria-label={`删除术语 ${item.source}`}
                    onClick={() =>
                      void run(() =>
                        api.saveGlossary(state.glossary.filter(g => g.source !== item.source)),
                      )
                    }
                  >
                    <Icon name="close" size={12} />
                  </button>
                </span>
              ))}
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
