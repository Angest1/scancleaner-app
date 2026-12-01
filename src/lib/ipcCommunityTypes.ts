import type { DevCandidate } from "./ipcDevTypes";

/** A candidate of the community catalog or of an imported winapp2.ini. */
export interface CommunityCandidate extends DevCandidate {
  /** `[[community.origin.catalog]]` or `[[community.origin.winapp2]]`. */
  origen: string;
}

export interface CommunityReport {
  candidates: CommunityCandidate[];
  waiting: number;
  imported: number;
  discarded: number;
}

export interface CommunityImportSummary {
  imported: number;
  discarded: number;
}
