import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

const CELL = "block w-[11px] h-[11px] rounded-[2px]";

/** Same colours as `treemapRenderer`, over the same grey tile. */
const ITEMS: { key: string; swatch: ReactNode }[] = [
  {
    key: "treemap.legend.used",
    swatch: <span className={`${CELL} bg-[rgba(255,255,255,0.38)]`} />,
  },
  {
    key: "treemap.legend.protected",
    swatch: <span className={`${CELL} bg-[rgba(253,224,71,0.5)]`} />,
  },
  {
    key: "treemap.legend.cloud",
    swatch: <span className={`${CELL} border border-[rgba(255,255,255,0.55)]`} />,
  },
  { key: "treemap.legend.rest", swatch: <span className={`${CELL} bg-[rgba(15,23,42,0.4)]`} /> },
  {
    key: "treemap.legend.corner",
    swatch: (
      <span className="block w-[11px] h-[11px] bg-[#f59e0b] [clip-path:polygon(0_0,100%_0,100%_100%)]" />
    ),
  },
  {
    key: "treemap.legend.share",
    swatch: (
      <span className="block w-[18px] h-[4px] rounded-full bg-[rgba(15,23,42,0.4)]">
        <span className="block w-[11px] h-full rounded-full bg-[rgba(255,255,255,0.86)]" />
      </span>
    ),
  },
];

const ARROW = "block w-0 h-0 border-x-[5px] border-x-transparent";

/** Same colours as `growthColors`; the arrows are drawn on the tiles as well. */
const GROWTH_ITEMS: { key: string; swatch: ReactNode }[] = [
  {
    key: "treemap.legend.grew",
    swatch: <span className={`${ARROW} border-b-[8px] border-b-[rgb(229,72,77)]`} />,
  },
  {
    key: "treemap.legend.shrank",
    swatch: <span className={`${ARROW} border-t-[8px] border-t-[rgb(48,164,108)]`} />,
  },
  {
    key: "treemap.legend.steady",
    swatch: <span className={`${CELL} bg-[rgb(87,97,117)]`} />,
  },
];

/**
 * One line under the treemap. The cells illustrate size: they are not disk sectors. With the
 * growth colours it explains those instead.
 */
export function TreemapLegend({ growth = "off" }: { growth?: "off" | "on" | "empty" }) {
  const { t } = useTranslation();
  if (growth !== "off") {
    return (
      <ul
        aria-label={t("treemap.legend.label")}
        className="flex items-center gap-x-5 m-0 p-0 list-none overflow-x-auto whitespace-nowrap text-[11.5px] text-fg-secondary"
      >
        {growth === "empty" ? (
          <li>{t("explorer.growthNeedsHistory")}</li>
        ) : (
          <>
            {GROWTH_ITEMS.map(({ key, swatch }) => (
              <li key={key} className="inline-flex items-center gap-1.5 shrink-0">
                <span
                  aria-hidden="true"
                  className="inline-grid place-items-center h-[19px] min-w-[19px]"
                >
                  {swatch}
                </span>
                {t(key)}
              </li>
            ))}
            <li className="shrink-0 text-fg-muted">{t("treemap.legend.growthScale")}</li>
          </>
        )}
      </ul>
    );
  }
  return (
    <ul
      aria-label={t("treemap.legend.label")}
      title={t("treemap.legend.note")}
      className="flex items-center gap-x-5 m-0 p-0 list-none overflow-x-auto whitespace-nowrap text-[11.5px] text-fg-secondary"
    >
      {ITEMS.map(({ key, swatch }) => (
        <li key={key} className="inline-flex items-center gap-1.5 shrink-0">
          <span
            aria-hidden="true"
            className="inline-grid place-items-center h-[19px] min-w-[19px] px-1 rounded-[5px] bg-[#576175]"
          >
            {swatch}
          </span>
          {t(key)}
        </li>
      ))}
    </ul>
  );
}
