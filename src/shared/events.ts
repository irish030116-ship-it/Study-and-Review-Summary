/** Rust가 화면으로 보내는 이벤트 이름. */
export const events = {
  /** 대화 진행 상황. 내용은 `TurnEvent` */
  turn: 'turn',
  /** 설정이 바뀜. 내용은 바뀐 뒤의 전체 `Settings` */
  settingsChanged: 'settings-changed',
  /** 캐릭터 창이 화면 밖으로 나간 길이. 내용은 `Insets` */
  insets: 'insets',
  /** 메뉴에서 캐릭터에게 시키는 일. 내용은 `CharacterRequest` */
  characterRequest: 'character-request',
  /** 메뉴에서 시킨 일을 하지 못한 이유. 내용은 `ErrorPayload` */
  problem: 'problem',
  /** 열려 있는 설정 창에 탭을 바꾸라고 알림. 내용은 `SettingsTab` */
  settingsTab: 'settings-tab',
  /** 대화하면서 기억이 늘거나 바뀜 */
  memoriesChanged: 'memories-changed',
  /** 마이크로 듣는 상태. 내용은 `ListenEvent` */
  listening: 'listening',
  /** 음성 인식 모델을 받거나 지움. 내용은 `WhisperModel[]` */
  whisperModels: 'whisper-models',
} as const;
