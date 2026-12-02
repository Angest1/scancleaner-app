// Types and calls of the Windows tools section: they mirror `src-tauri/src/commands/native_tools.rs`.

import { invoke } from "@tauri-apps/api/core";

export type ReadStatus = "ok" | "needs_admin" | "unavailable";
export type NativeTool = "system_protection" | "disk_cleanup" | "storage_settings";

export interface ShadowStorageEntry {
  drive: string | null;
  usedBytes: number;
  allocatedBytes: number;
  /** `null`: the maximum is not limited. */
  maxBytes: number | null;
}

export interface NativeToolsReport {
  isElevated: boolean;
  shadow: { status: ReadStatus; entries: ShadowStorageEntry[] };
  windowsOld: { exists: boolean; path: string | null; allocatedBytes: number | null };
  /** The text of the tool as it printed it. It is never turned into a state. */
  compactOs: { status: ReadStatus; text: string | null };
}

export interface CompressPreview {
  path: string;
  files: number;
  logicalBytes: number;
  /** Real size on the disk; `null`: it could not be measured. */
  allocatedBytes: number | null;
}

export interface CompressProgress {
  path: string;
  phase: "compressing" | "measuring";
  elapsedMs: number;
}

export interface CompressResult {
  path: string;
  status: "completed" | "partial" | "cancelled" | "failed";
  detail: string | null;
  /** Real sizes on the disk; `null`: it could not be measured. */
  beforeBytes: number | null;
  afterBytes: number | null;
}

export const nativeToolsApi = {
  report: () => invoke<NativeToolsReport>("cmd_native_tools_report"),
  open: (tool: NativeTool) => invoke<void>("cmd_native_tool_open", { tool }),
  compressPreview: (path: string) => invoke<CompressPreview>("cmd_compress_preview", { path }),
  compressExecute: (path: string) =>
    invoke<CompressResult>("cmd_compress_execute", { path, confirmed: true }),
  compressCancel: () => invoke<void>("cmd_compress_cancel"),
};
