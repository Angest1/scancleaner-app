// Types of the search: they mirror `src-tauri/src/search/` and `src-tauri/src/commands/search.rs`.

export type SearchNameMode = "contains" | "wildcard" | "regex";
export type SearchKind = "any" | "file" | "folder";
export type SearchSortKey = "name" | "size" | "modified" | "path";
export type RelativeUnit = "hours" | "days" | "weeks" | "months" | "years";
export type TypeCategoryKey =
  | "video"
  | "image"
  | "audio"
  | "documents"
  | "archives"
  | "executables"
  | "code"
  | "other";

export interface RelativeSpan {
  amount: number;
  unit: RelativeUnit;
}

export interface SearchQuery {
  name: { text: string; mode: SearchNameMode };
  /** Without the dot. */
  extensions: string[];
  categories: TypeCategoryKey[];
  /** Size on disk, both limits included. */
  minBytes: number | null;
  maxBytes: number | null;
  modified: {
    /** Unix seconds, included. */
    after: number | null;
    before: number | null;
    within: RelativeSpan | null;
    olderThan: RelativeSpan | null;
  };
  pathInclude: string[];
  pathExclude: string[];
  /** `true`: only files in the cloud; `false`: only local ones; `null`: either. */
  cloud: boolean | null;
  compressed: boolean | null;
  /** `true`: only hidden items; `false`: only visible ones. */
  hidden: boolean | null;
  system: boolean | null;
  kind: SearchKind;
  /** One drive (`C:\`); `null` searches every indexed drive. */
  driveRoot: string | null;
  sort: { key: SearchSortKey; descending: boolean };
}

export interface SearchSummary {
  searchId: number;
  totalMatches: number;
  fileMatches: number;
  folderMatches: number;
  totalBytes: number;
  /** Rows the list can ask for. */
  shown: number;
  truncated: boolean;
  emptyQuery: boolean;
  cancelled: boolean;
  elapsedMs: number;
}

export interface SearchRow {
  driveRoot: string;
  nodeId: number;
  name: string;
  fullPath: string;
  /** `file`, `dir`, `symlink`, `junction` or `cloudplaceholder`. */
  kind: string;
  allocatedBytes: number;
  logicalBytes: number;
  lastWriteTs: number;
  typeCat: string;
  originCat: string;
  isProtected: boolean;
  protectionReason: string | null;
  isCloudOnly: boolean;
  isCompressed: boolean;
  isHidden: boolean;
  isSystem: boolean;
  /** Left the index after the search. */
  gone: boolean;
}

export interface SearchRowRef {
  driveRoot: string;
  nodeId: number;
}

export interface SavedSearch {
  id: string;
  name: string;
  query: SearchQuery;
}
