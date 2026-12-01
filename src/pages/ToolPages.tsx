import type { NavPage } from "../components/AppHeader";
import type { DriveInfo } from "../lib/ipc";
import { BrowsersView } from "./BrowsersView";
import { ChangesView } from "./ChangesView";
import { CommunityCleanersView } from "./CommunityCleanersView";
import { DownloadsView } from "./DownloadsView";
import { DuplicatesView } from "./DuplicatesView";
import { EmptiesView } from "./EmptiesView";
import { GamingView } from "./GamingView";
import { WindowsToolsView } from "./WindowsToolsView";

interface ToolPagesProps {
  page: NavPage;
  drives: DriveInfo[];
  onToast: (message: string) => void;
}

/** Views that only need the drives and a place for their notices. */
export function ToolPages({ page, drives, onToast }: ToolPagesProps) {
  if (page === "browsers") return <BrowsersView onToast={onToast} />;
  if (page === "community") return <CommunityCleanersView onToast={onToast} />;
  if (page === "gaming") return <GamingView onToast={onToast} />;
  if (page === "duplicates") return <DuplicatesView drives={drives} onToast={onToast} />;
  if (page === "empties") return <EmptiesView />;
  if (page === "downloads") return <DownloadsView />;
  if (page === "windows_tools") return <WindowsToolsView onToast={onToast} />;
  if (page === "changes") return <ChangesView drives={drives} />;
  return null;
}
