import {
  AppWindow,
  Boxes,
  Code2,
  CopyCheck,
  Download,
  FolderTree,
  FolderX,
  Gamepad2,
  Globe,
  History,
  Home,
  PackageMinus,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Settings,
  ShieldCheck,
  Sparkles,
  TrendingUp,
  Wrench,
} from "lucide-react";
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { useSlidingThumb } from "../hooks/useSlidingThumb";
import type { ElevationStatus, SyncStatusDto } from "../lib/ipc";
import type { NavPage } from "./AppHeader";
import { ElevationBanner } from "./ElevationBanner";
import { SyncStatusPill } from "./SyncStatusPill";
import { BrandMark } from "./ui/BrandMark";
import { ThemeToggle } from "./ui/ThemeToggle";

const NAV_GROUPS: {
  title: string;
  items: { id: NavPage; label: string; icon: typeof Home }[];
}[] = [
  {
    title: "nav.analysis",
    items: [
      { id: "home", label: "nav.home", icon: Home },
      { id: "explorer", label: "nav.explorer", icon: FolderTree },
    ],
  },
  {
    title: "nav.cleanup",
    items: [
      { id: "cleaner", label: "nav.cleaner", icon: Sparkles },
      { id: "dev_cleaner", label: "nav.dev", icon: Code2 },
      { id: "duplicates", label: "nav.duplicates", icon: CopyCheck },
      { id: "empties", label: "nav.empties", icon: FolderX },
      { id: "downloads", label: "nav.downloads", icon: Download },
      { id: "gaming", label: "nav.gaming", icon: Gamepad2 },
      { id: "community", label: "nav.community", icon: Boxes },
      { id: "browsers", label: "nav.browsers", icon: Globe },
      { id: "apps", label: "nav.apps", icon: AppWindow },
      { id: "preinstalled", label: "nav.preinstalled", icon: PackageMinus },
    ],
  },
  {
    title: "nav.system",
    items: [
      { id: "protected", label: "nav.protected", icon: ShieldCheck },
      { id: "history", label: "nav.history", icon: History },
      { id: "changes", label: "nav.changes", icon: TrendingUp },
      { id: "windows_tools", label: "nav.windowsTools", icon: Wrench },
      { id: "settings", label: "nav.settings", icon: Settings },
    ],
  },
];

interface AppSidebarProps {
  page: NavPage;
  collapsed: boolean;
  scanningDrive: string | null;
  activeDriveRoot: string | null;
  syncStatus: SyncStatusDto;
  elevation: ElevationStatus | null;
  theme: "light" | "dark";
  onSelectPage: (next: NavPage) => void;
  onToggleCollapse: () => void;
  onManualSync: () => void;
  onRelaunchAdmin: () => void;
  onToggleTheme: () => void;
  onOpenSearch: () => void;
}

/**
 * Wide-screen (`xl:`) desktop navigation sidebar with unified 9px radius geometry,
 * subtle active left indicator, collapsible icon rail (larger from `2xl:`), and flush utility footer.
 */
export function AppSidebar({
  page,
  collapsed,
  scanningDrive,
  activeDriveRoot,
  syncStatus,
  elevation,
  theme,
  onSelectPage,
  onToggleCollapse,
  onManualSync,
  onRelaunchAdmin,
  onToggleTheme,
  onOpenSearch,
}: AppSidebarProps) {
  const { t } = useTranslation();
  const navRef = useRef<HTMLElement>(null);
  const thumbRef = useRef<HTMLSpanElement>(null);
  useSlidingThumb(navRef, thumbRef, page);
  return (
    <aside
      aria-label={t("nav.sidebar")}
      className={`hidden xl:flex relative z-30 shrink-0 h-full flex-col justify-between bg-shell backdrop-blur-md border-r border-border-subtle transition-[width] duration-200 ease-out ${
        collapsed ? "w-[68px] 2xl:w-[84px] px-2.5" : "w-[232px] 2xl:w-[272px] px-3"
      } py-3.5`}
    >
      {/* Top brand + collapse control */}
      <div className="flex flex-col gap-5 min-h-0 flex-1">
        <div
          className={`flex items-center ${
            collapsed ? "flex-col gap-2.5" : "justify-between gap-2 px-0.5"
          }`}
        >
          <button
            type="button"
            onClick={() => onSelectPage("home")}
            className="flex items-center gap-2.5 bg-transparent border-0 p-0.5 rounded-[9px] cursor-pointer hover:opacity-90 transition-opacity min-w-0"
            title={t("nav.goHome")}
          >
            <BrandMark size={28} />
            {!collapsed && (
              <div className="sc-appear text-left leading-tight min-w-0">
                <div
                  className="text-[14px] 2xl:text-[16px] font-bold tracking-[-0.02em] text-fg-primary truncate"
                  translate="no"
                >
                  ScanCleaner
                </div>
                <div className="text-[10.5px] 2xl:text-[12px] text-fg-muted truncate">
                  {scanningDrive
                    ? t("nav.scanning", { scanningDrive })
                    : activeDriveRoot
                      ? t("nav.drive", { activeDriveRoot })
                      : "Windows Disk Suite"}
                </div>
              </div>
            )}
          </button>

          <button
            type="button"
            onClick={onToggleCollapse}
            title={collapsed ? t("nav.expandSidebar") : t("nav.collapseSidebar")}
            aria-label={collapsed ? t("nav.expandSidebar") : t("nav.collapseSidebar")}
            className="w-8 h-8 2xl:w-[38px] 2xl:h-[38px] rounded-[9px] bg-transparent hover:bg-elevated border border-transparent hover:border-border-default grid place-items-center text-fg-muted hover:text-fg-primary cursor-pointer shrink-0 transition-[background-color,color,border-color,transform] duration-140 active:scale-[0.97]"
          >
            {collapsed ? (
              <PanelLeftOpen size={15} className="2xl:size-[22px]" />
            ) : (
              <PanelLeftClose size={15} className="2xl:size-[18px]" />
            )}
          </button>
        </div>

        <button
          type="button"
          onClick={onOpenSearch}
          title={t("search.open")}
          aria-label={collapsed ? t("search.open") : undefined}
          aria-keyshortcuts="Control+F"
          className={`flex items-center shrink-0 rounded-[9px] bg-elevated/70 border border-border-default text-fg-secondary hover:text-fg-primary hover:border-border-strong cursor-pointer transition-[background-color,color,border-color,transform] duration-140 active:scale-[0.97] ${
            collapsed
              ? "w-9 h-9 2xl:w-[48px] 2xl:h-[48px] justify-center self-center"
              : "w-full h-9 2xl:h-[42px] gap-2.5 px-2.5"
          }`}
        >
          <Search size={15} className="shrink-0 2xl:size-[18px]" aria-hidden="true" />
          {!collapsed && (
            <>
              <span className="sc-appear flex-1 truncate text-left text-[12.5px] 2xl:text-[14px] font-medium">
                {t("search.open")}
              </span>
              <kbd className="mono text-[10.5px] text-fg-muted">Ctrl+F</kbd>
            </>
          )}
        </button>

        {/* Grouped navigation links */}
        <nav
          ref={navRef}
          aria-label={t("nav.main")}
          className="relative flex flex-col gap-4 overflow-y-auto pr-0.5"
        >
          <span
            ref={thumbRef}
            aria-hidden="true"
            className="sc-thumb rounded-[9px] bg-tile border border-accent-border shadow-[0_1px_6px_-2px_rgba(59,110,245,0.22)]"
          >
            {!collapsed && (
              <span className="absolute -left-px top-1/2 -translate-y-1/2 w-[3px] h-4 2xl:h-5 rounded-r-full bg-accent" />
            )}
          </span>
          {NAV_GROUPS.map((group) => (
            <div
              key={group.title}
              className={`flex flex-col gap-1 ${collapsed ? "items-center" : ""}`}
            >
              {!collapsed && (
                <div className="sc-appear px-2.5 pb-0.5 text-[10.5px] 2xl:text-[11.5px] font-semibold uppercase tracking-[0.06em] text-fg-muted">
                  {t(group.title)}
                </div>
              )}
              {group.items.map((item) => {
                const Icon = item.icon;
                const active = page === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-current={active ? "page" : undefined}
                    data-active={active}
                    title={collapsed ? t(item.label) : undefined}
                    onClick={() => onSelectPage(item.id)}
                    className={`relative flex items-center ${
                      collapsed
                        ? "w-9 h-9 2xl:w-[48px] 2xl:h-[48px] justify-center px-0"
                        : "w-full h-9 2xl:h-[42px] gap-2.5 2xl:gap-3 px-2.5 2xl:px-3"
                    } rounded-[9px] text-[12.5px] 2xl:text-[14px] font-medium border border-transparent bg-transparent cursor-pointer transition-[background-color,color,transform] duration-140 active:scale-[0.97] ${
                      active
                        ? "text-accent"
                        : "text-fg-secondary hover:text-fg-primary hover:bg-elevated/80"
                    }`}
                  >
                    <Icon
                      size={15}
                      className={`shrink-0 ${collapsed ? "2xl:size-[22px]" : "2xl:size-[18px]"}`}
                      aria-hidden="true"
                    />
                    {!collapsed && <span className="sc-appear truncate">{t(item.label)}</span>}
                  </button>
                );
              })}
            </div>
          ))}
        </nav>
      </div>

      {/* Uniform flush bottom utility footer (32px controls, 38px from `2xl:`) */}
      <div
        className={`pt-3 mt-3 border-t border-border-subtle flex flex-col gap-2 ${
          collapsed ? "items-center" : ""
        }`}
      >
        {collapsed ? (
          <>
            <SyncStatusPill status={syncStatus} onManualSync={onManualSync} iconOnly />
            <ElevationBanner
              elevation={elevation}
              activeDrive={activeDriveRoot}
              onRelaunch={onRelaunchAdmin}
              layout="icon"
            />
            <ThemeToggle resolved={theme} onToggle={onToggleTheme} />
          </>
        ) : (
          <>
            <div className="flex items-center gap-2 w-full">
              <SyncStatusPill
                status={syncStatus}
                onManualSync={onManualSync}
                className="flex-1 justify-start"
              />
              <ThemeToggle resolved={theme} onToggle={onToggleTheme} />
            </div>
            <ElevationBanner
              elevation={elevation}
              activeDrive={activeDriveRoot}
              onRelaunch={onRelaunchAdmin}
              layout="sidebar"
            />
          </>
        )}
      </div>
    </aside>
  );
}
