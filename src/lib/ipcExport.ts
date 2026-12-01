// Export of the results: mirrors `src-tauri/src/commands/export.rs`.

import { invoke } from "@tauri-apps/api/core";

export type ExportFormat = "csv" | "json";

export type ExportSource =
  /** The items inside a folder of the Explorer. */
  | { kind: "view"; driveRoot: string | null; nodeId: number }
  /** The rows of a search, or only the ones in `selection`. */
  | {
      kind: "search";
      searchId: number;
      selection: { driveRoot: string; nodeId: number }[] | null;
    }
  | { kind: "duplicates"; scanId: number };

export const exportApi = {
  /** The path of the file written, or `null` if the user cancelled the folder dialog. */
  exportEntries: (source: ExportSource, format: ExportFormat) =>
    invoke<string | null>("cmd_export_entries", { source, format }),
};
