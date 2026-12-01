export type CloseAction = "ask" | "tray" | "exit";

/** Low free space: below `percent` or below `gb`, whichever is larger. */
export interface SpaceThreshold {
  enabled: boolean;
  percent: number;
  gb: number;
}

export interface LowSpaceSettings {
  general: SpaceThreshold;
  /** Overrides by drive root (`C:\`). */
  drives: Record<string, SpaceThreshold>;
}

export type BackgroundPrompt =
  | { kind: "close" }
  | { kind: "quit_busy" }
  | { kind: "quick_clean"; bytes: number };

export interface BackgroundRequest {
  page: "home" | "dev_cleaner" | "settings" | null;
  prompt: BackgroundPrompt | null;
  /** Folder to open in the treemap (Explorer's menu). */
  folder?: string | null;
}

export type QuitChoice = "wait" | "stop" | "cancel";

/** Whether the index is already in memory when the window opens. */
export type IndexState = "ready" | "loading" | "none";

export interface AutostartStatus {
  registered: boolean;
  disabledByUser: boolean;
}
