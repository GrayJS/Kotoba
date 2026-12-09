import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AppState,
  AudioApp,
  Bridge,
  GlossaryTerm,
  Languages,
  RecordingSessionRecord,
  ServiceUpdate,
  Settings,
} from './shared';

export const api: Bridge = {
  getState: () => invoke<AppState>('get_state'),
  listApps: () => invoke<AudioApp[]>('list_apps'),
  start: (app: AudioApp) => invoke<void>('start_capture', { app }),
  stop: () => invoke<void>('stop_capture'),
  checkDevice: () => invoke<void>('check_device'),
  openConfig: () => invoke<void>('open_config'),
  updateSettings: (patch: Partial<Settings>) => invoke<void>('update_settings', { patch }),
  resetPosition: () => invoke<void>('reset_position'),
  openModels: () => invoke<void>('open_models'),
  downloadModel: () => invoke<void>('download_model'),
  saveLanguages: (languages: Languages) => invoke<void>('save_languages', { languages }),
  saveService: (service: ServiceUpdate) => invoke<void>('save_service', { service }),
  overlayRegions: regions => invoke<void>('overlay_regions', { regions }),
  dragOverlay: phase => invoke<void>('drag_overlay', { phase }),
  checkUpdates: () => invoke<void>('check_updates'),
  openUpdate: target => invoke<void>('open_update', { target }),
  detectLocalSetup: () => invoke<void>('detect_local_setup'),
  prepareLocalSetup: () => invoke<void>('prepare_local_setup'),
  cancelLocalSetup: () => invoke<void>('cancel_local_setup'),
  listRecordings: () => invoke<RecordingSessionRecord[]>('list_recordings'),
  openRecordingPath: path => invoke<void>('open_recording_path', { path: path ?? null }),
  deleteRecording: id => invoke<void>('delete_recording', { id }),
  exportRecordingSrt: id => invoke<string>('export_recording_srt', { id }),
  readRecordingAudio: id => invoke<ArrayBuffer>('read_recording_audio', { id }),
  saveGlossary: (glossary: GlossaryTerm[]) => invoke<void>('save_glossary', { glossary }),
  onState: callback => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void listen<AppState>('state:changed', event => {
      if (active) callback(event.payload);
    }).then(fn => {
      if (active) unlisten = fn;
      else fn();
    });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  },
};
