import { invoke } from '@tauri-apps/api/core';
import type { AppInfo } from './generated/AppInfo';
import type { Bootstrap } from './generated/Bootstrap';
import type { EndpointInfo } from './generated/EndpointInfo';
import type { ErrorPayload } from './generated/ErrorPayload';
import type { Grip } from './generated/Grip';
import type { HitRegion } from './generated/HitRegion';
import type { KeyStatus } from './generated/KeyStatus';
import type { Memory } from './generated/Memory';
import type { MemoryDraft } from './generated/MemoryDraft';
import type { MessagePage } from './generated/MessagePage';
import type { ProactiveStatus } from './generated/ProactiveStatus';
import type { ScreenOffer } from './generated/ScreenOffer';
import type { SecretSlot } from './generated/SecretSlot';
import type { Settings } from './generated/Settings';
import type { SettingsTab } from './generated/SettingsTab';
import type { Voice } from './generated/Voice';
import type { WhisperModel } from './generated/WhisperModel';

/** 설정에서 바뀐 부분만 담는다. */
export type SettingsPatch = { [Section in keyof Settings]?: Partial<Settings[Section]> };

/** Rust 쪽 명령 목록. 화면에서는 `invoke`를 직접 부르지 않고 이 객체만 쓴다. */
export const commands = {
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  getSettings: () => invoke<Settings>('get_settings'),
  updateSettings: (patch: SettingsPatch) => invoke<Settings>('update_settings', { patch }),
  /** `screen`은 `captureScreen`으로 받은 미리 보기의 번호다. */
  sendMessage: (text: string, screen: number | null = null) => invoke<void>('send_message', { text, screen }),
  cancelReply: () => invoke<void>('cancel_reply'),
  openSettings: (tab?: SettingsTab) => invoke<void>('open_settings', { tab: tab ?? null }),
  /** 화면을 한 장 가져온다. 보내려면 사용자가 확인한 뒤에 `sendMessage`에 번호를 넘긴다. */
  captureScreen: () => invoke<ScreenOffer>('capture_screen'),
  discardScreen: () => invoke<void>('discard_screen'),
  /** 마우스로 누를 수 있는 곳을 알린다. 나머지는 마우스가 통과한다. */
  setHitRegions: (regions: HitRegion[]) => invoke<void>('set_hit_regions', { regions }),
  startDragging: (grip: Grip) => invoke<void>('start_dragging', { grip }),
  /** 허용 범위를 벗어나면 Rust가 바로잡는다. */
  setCharacterScale: (scale: number) => invoke<void>('set_character_scale', { scale }),
  showMenu: () => invoke<void>('show_menu'),
  keyStatus: () => invoke<KeyStatus[]>('key_status'),
  saveApiKey: (slot: SecretSlot, key: string) => invoke<void>('save_api_key', { slot, key }),
  deleteApiKey: (slot: SecretSlot) => invoke<void>('delete_api_key', { slot }),
  describeEndpoint: (url: string) => invoke<EndpointInfo>('describe_endpoint', { url }),
  listLlmModels: () => invoke<string[]>('list_llm_models'),
  listMemories: () => invoke<Memory[]>('list_memories'),
  addMemory: (draft: MemoryDraft) => invoke<Memory>('add_memory', { draft }),
  editMemory: (id: number, draft: MemoryDraft) => invoke<void>('edit_memory', { id, draft }),
  deleteMemory: (id: number) => invoke<void>('delete_memory', { id }),
  clearMemories: () => invoke<void>('clear_memories'),
  /** `before`번 대화보다 오래된 대화를 읽는다. 비워 두면 가장 최근 대화다. */
  listMessages: (before: number | null = null) => invoke<MessagePage>('list_messages', { before }),
  clearMessages: () => invoke<void>('clear_messages'),
  /** 읽을 글자가 없으면 길이가 0인 값을 돌려준다. */
  synthesizeSpeech: (text: string) => invoke<ArrayBuffer>('synthesize_speech', { text }),
  listSystemVoices: () => invoke<Voice[]>('list_system_voices'),
  /** 말이 끝나면 들은 글을, 그만두면 `null`을 돌려준다. */
  listen: () => invoke<string | null>('listen'),
  finishListening: () => invoke<void>('finish_listening'),
  cancelListening: () => invoke<void>('cancel_listening'),
  listWhisperModels: () => invoke<WhisperModel[]>('list_whisper_models'),
  /** 다 받으면 `true`, 도중에 취소하면 `false`를 돌려준다. */
  downloadWhisperModel: (id: string) => invoke<boolean>('download_whisper_model', { id }),
  cancelModelDownload: () => invoke<void>('cancel_model_download'),
  removeWhisperModel: (id: string) => invoke<void>('remove_whisper_model', { id }),
  proactiveStatus: () => invoke<ProactiveStatus>('proactive_status'),
  /** 캐릭터가 지금 바로 말을 걸어 본다. 이야기하는 중이면 실패한다. */
  previewProactive: () => invoke<void>('preview_proactive'),
  appInfo: () => invoke<AppInfo>('app_info'),
  openDataFolder: () => invoke<void>('open_data_folder'),
};

const UNKNOWN_ERROR: ErrorPayload = {
  code: 'internal',
  message: '앱 안에서 예상하지 못한 문제가 생겼어요.',
  hint: '같은 문제가 계속되면 앱을 다시 시작해 주세요.',
  settingsTab: null,
};

/** 명령이 실패했을 때 받은 값을 화면에 보여 줄 수 있는 형태로 바꾼다. */
export function toErrorPayload(error: unknown): ErrorPayload {
  const looksLikePayload =
    typeof error === 'object' && error !== null && 'code' in error && 'message' in error;
  return looksLikePayload ? (error as ErrorPayload) : UNKNOWN_ERROR;
}
