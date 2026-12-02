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
  Menu,
  PackageMinus,
  Search,
  Settings,
  ShieldCheck,
  Sparkles,
  TrendingUp,
  Wrench,
  X,
} from "lucide-react";
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { usePresence } from "../hooks/usePresence";
import { useSlidingThumb } from "../hooks/useSlidingThumb";
import type { ElevationStatus, SyncStatusDto } from "../lib/ipc";
import { ElevationBanner } from "./ElevationBanner";
import { SyncStatusPill } from "./SyncStatusPill";
import { BrandMark } from "./ui/BrandMark";
import { ThemeToggle } from "./ui/ThemeToggle";

export type NavPage =
  | "home"
  | "explorer"
  | "cleaner"
  | "dev_cleaner"
  | "duplicates"
  | "empties"
  | "downloads"
  | "gaming"
  | "community"
  | "browsers"
  | "apps"
  | "preinstalled"
  | "protected"
  | "history"
  | "changes"
  | "windows_tools"
  | "settings";

const NAV_ITEMS: { id: NavPage; label: string; icon: typeof Home }[] = [
  { id: "home", label: "nav.home", icon: Home },
  { id: "explorer", label: "nav.explorer", icon: FolderTree },
  { id: "cleaner", label: "nav.cleanerShort", icon: Sparkles },
  { id: "dev_cleaner", label: "nav.devShort", icon: Code2 },
  { id: "duplicates", label: "nav.duplicates", icon: CopyCheck },
  { id: "empties", label: "nav.empties", icon: FolderX },
  { id: "downloads", label: "nav.downloads", icon: Download },
  { id: "gaming", label: "nav.gaming", icon: Gamepad2 },
  { id: "community", label: "nav.communityShort", icon: Boxes },
  { id: "browsers", label: "nav.browsersShort", icon: Globe },
  { id: "apps", label: "nav.appsShort", icon: AppWindow },
  { id: "preinstalled", label: "nav.preinstalledShort", icon: PackageMinus },
  { id: "protected", label: "nav.protectedShort", icon: ShieldCheck },
  { id: "history", label: "nav.history", icon: History },
  { id: "changes", label: "nav.changes", icon: TrendingUp },
  { id: "windows_tools", label: "nav.windowsTools", icon: Wrench },
  { id: "settings", label: "nav.settings", icon: Settings },
];

interface AppHeaderProps {
  page: NavPage;
  mobileMenuOpen: boolean;
  scanningDrive: string | null;
  activeDriveRoot: string | null;
  syncStatus: SyncStatusDto;
  elevation: ElevationStatus | null;
  theme: "light" | "dark";
  onSelectPage: (next: NavPage) => void;
  onToggleMobileMenu: () => void;
  onManualSync: () => void;
  onRelaunchAdmin: () => void;
  onToggleTheme: () => void;
  onOpenSearch: () => void;
}

export function AppHeader({
  page,
  mobileMenuOpen,
  scanningDrive,
  activeDriveRoot,
  syncStatus,
  elevation,
  theme,
  onSelectPage,
  onToggleMobileMenu,
  onManualSync,
  onRelaunchAdmin,
  onToggleTheme,
  onOpenSearch,
}: AppHeaderProps) {
  const { t } = useTranslation();
  const navRef = useRef<HTMLElement>(null);
  const thumbRef = useRef<HTMLSpanElement>(null);
  const menu = usePresence(mobileMenuOpen);
  useSlidingThumb(navRef, thumbRef, page);
  return (
    <header className="xl:hidden relative z-30 shrink-0 h-14 px-4 sm:px-6 bg-shell backdrop-blur-md border-b border-border-subtle">
      <div className="h-full max-w-[1440px] mx-auto flex items-center justify-between gap-3">
        <div className="flex items-center gap-3 shrink-0">
          <button
            type="button"
            onClick={() => onSelectPage("home")}
            className="flex items-center gap-2.5 bg-transparent border-0 p-1 -ml-1 rounded-[9px] cursor-pointer hover:opacity-90 transition-opacity"
            title={t("nav.goHome")}
          >
            <BrandMark size={28} />
            <div className="text-left leading-tight">
              <div
                className="text-[14px] font-bold tracking-[-0.02em] text-fg-primary"
                translate="no"
              >
                ScanCleaner
              </div>
              <div className="text-[10.5px] text-fg-muted hidden sm:block">
                {scanningDrive
                  ? t("nav.scanning", { scanningDrive })
                  : activeDriveRoot
                    ? t("nav.drive", { activeDriveRoot })
                    : "Windows Disk Suite"}
              </div>
            </div>
          </button>
        </div>

        {/* Unified segmented navigation bar matching the 32px / 9px control grammar: only icons until
            the labels fit. It scrolls before covering the brand, however long a language is. */}
        <nav
          ref={navRef}
          aria-label={t("nav.main")}
          className="relative hidden lg:flex min-w-0 overflow-x-auto [scrollbar-width:none] items-center gap-0.5 p-1 rounded-[11px] bg-elevated/90 border border-border-default"
        >
          <span
            ref={thumbRef}
            aria-hidden="true"
            className="sc-thumb rounded-[8px] bg-tile border border-accent-border shadow-[0_1px_4px_-1px_rgba(32,28,76,0.14)]"
          />
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = page === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={active ? "page" : undefined}
                data-active={active}
                aria-label={t(item.label)}
                title={t(item.label)}
                onClick={() => onSelectPage(item.id)}
                className={`relative inline-flex shrink-0 items-center h-7.5 px-2.5 rounded-[8px] text-[12px] font-medium cursor-pointer border border-transparent bg-transparent transition-[background-color,color,transform] duration-140 active:scale-[0.97] ${
                  active
                    ? "text-accent"
                    : "text-fg-secondary hover:text-fg-primary hover:bg-panel/60"
                }`}
              >
                <Icon size={13} className="shrink-0 min-[1180px]:hidden" aria-hidden="true" />
                <span className="hidden min-[1180px]:inline">{t(item.label)}</span>
              </button>
            );
          })}
        </nav>

        {/* Uniform 32px utility cluster */}
        <div className="flex items-center gap-2 shrink-0">
          <SyncStatusPill status={syncStatus} onManualSync={onManualSync} />
          <ElevationBanner
            elevation={elevation}
            activeDrive={activeDriveRoot}
            onRelaunch={onRelaunchAdmin}
            layout="inline"
          />
          <button
            type="button"
            onClick={onOpenSearch}
            title={t("search.open")}
            aria-label={t("search.open")}
            aria-keyshortcuts="Control+F"
            className="w-8 h-8 rounded-[9px] bg-elevated/85 border border-border-default hover:border-border-strong grid place-items-center text-fg-primary cursor-pointer transition-[background-color,border-color,transform] duration-140 active:scale-[0.97]"
          >
            <Search size={15} aria-hidden="true" />
          </button>
          <ThemeToggle resolved={theme} onToggle={onToggleTheme} />
          <button
            type="button"
            onClick={onToggleMobileMenu}
            aria-label={mobileMenuOpen ? t("nav.closeMenu") : t("nav.openMenu")}
            className="lg:hidden w-8 h-8 rounded-[9px] bg-elevated/85 border border-border-default hover:border-border-strong grid place-items-center text-fg-primary cursor-pointer transition-[background-color,border-color,transform] duration-140 active:scale-[0.97]"
          >
            {mobileMenuOpen ? (
              <X key="x" size={15} className="sc-icon-swap" />
            ) : (
              <Menu key="menu" size={15} className="sc-icon-swap" />
            )}
          </button>
        </div>
      </div>

      {menu.mounted && (
        <div
          data-open={menu.visible}
          inert={!mobileMenuOpen}
          className="sc-popover lg:hidden absolute left-4 right-4 top-[60px] z-50 rounded-[12px] bg-tile border border-border-default p-2 grid grid-cols-2 sm:grid-cols-4 gap-1.5 shadow-[var(--shadow-floating)]"
        >
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = page === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={active ? "page" : undefined}
                onClick={() => onSelectPage(item.id)}
                className={`flex items-center gap-2 h-9 px-3 rounded-[9px] text-[12.5px] font-medium border cursor-pointer transition-colors ${
                  active
                    ? "bg-accent-soft text-accent border-accent-border"
                    : "bg-transparent text-fg-secondary border-transparent hover:bg-elevated hover:text-fg-primary"
                }`}
              >
                <Icon size={14} aria-hidden="true" />
                <span>{t(item.label)}</span>
              </button>
            );
          })}
        </div>
      )}
    </header>
  );
}
