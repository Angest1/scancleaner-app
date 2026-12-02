import { useTranslation } from "react-i18next";
import { formatBytes, formatDurationMs, formatUnixTs } from "../../lib/format";
import type { FilePreview } from "../../lib/ipcPreview";
import { Badge } from "../ui/Badge";

/** Text shown from the start of a file: the same limit as the engine's. */
const TEXT_LIMIT_BYTES = 256 * 1024;

function Props({ rows }: { rows: [string, string | null | undefined][] }) {
  const { t } = useTranslation();
  return (
    <dl className="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1.5 text-[12.5px]">
      {rows.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-fg-secondary">{label}</dt>
          <dd className="m-0 mono text-fg-primary break-all">
            {value || <span className="text-fg-muted">{t("preview.notAvailable")}</span>}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Thumbnail({ src, name }: { src: string | null; name: string }) {
  const { t } = useTranslation();
  if (!src) return <p className="m-0 text-[12px] text-fg-muted">{t("preview.notAvailable")}</p>;
  return (
    <img
      src={src}
      alt={t("preview.thumbnailAlt", { name })}
      className="max-h-[200px] max-w-[256px] rounded-[8px] border border-border-subtle self-start"
    />
  );
}

/** What the engine found, painted as plain text and images it generated: never as markup. */
export function PreviewBody({ data }: { data: FilePreview }) {
  const { t } = useTranslation();
  const when = (v: number | null) => (v ? formatUnixTs(v) : null);
  const dims = (w: number | null, h: number | null) => (w && h ? `${w} x ${h}` : null);
  const base: [string, string | null][] = [
    [t("preview.prop.size"), formatBytes(data.size)],
    [t("preview.prop.allocated"), data.allocated === null ? null : formatBytes(data.allocated)],
    [t("preview.prop.created"), when(data.created)],
    [t("preview.prop.modified"), when(data.modified)],
    [t("preview.prop.accessed"), when(data.accessed)],
    [t("preview.prop.path"), data.path],
  ];
  const media = data.media;

  if (data.kind === "cloud" || data.kind === "unsupported") {
    const cloud = data.kind === "cloud";
    return (
      <>
        <div className="flex items-center gap-2">
          <Badge tone={cloud ? "accent" : "warning"}>
            {t(cloud ? "preview.cloudTitle" : "preview.linkTitle")}
          </Badge>
        </div>
        <p className="m-0 text-[12.5px] text-fg-secondary">
          {t(cloud ? "preview.cloudHint" : "preview.linkHint")}
        </p>
        <Props rows={base} />
      </>
    );
  }
  if (data.kind === "image") {
    return (
      <>
        {data.image ? (
          <img
            src={data.image}
            alt={t("preview.imageAlt", { name: data.name })}
            className="max-h-[48vh] max-w-full object-contain self-center rounded-[8px] bg-canvas"
          />
        ) : (
          data.note && (
            <p className="m-0 text-[12.5px] text-warning-text">{t(`preview.note.${data.note}`)}</p>
          )
        )}
        <Props rows={[[t("preview.prop.dimensions"), dims(data.width, data.height)], ...base]} />
      </>
    );
  }
  if (data.kind === "text") {
    return (
      <>
        {data.text ? (
          <pre className="m-0 mono text-[12px] leading-[1.5] text-fg-primary bg-canvas border border-border-subtle rounded-[8px] p-3 max-h-[46vh] overflow-auto whitespace-pre-wrap break-words">
            {data.text}
          </pre>
        ) : (
          <p className="m-0 text-[12.5px] text-fg-muted">{t("preview.empty")}</p>
        )}
        {data.truncated && (
          <p className="m-0 text-[12px] text-fg-secondary">
            {t("preview.truncated", { size: formatBytes(TEXT_LIMIT_BYTES) })}
          </p>
        )}
        <Props rows={[[t("preview.prop.encoding"), data.encoding], ...base]} />
      </>
    );
  }
  if (data.kind === "pdf" && data.image) {
    return (
      <>
        <img
          src={data.image}
          alt={t("preview.pdfPageAlt", { name: data.name })}
          className="max-h-[48vh] max-w-full object-contain self-center rounded-[8px] bg-canvas"
        />
        <Props rows={base} />
      </>
    );
  }
  if (data.kind === "media" || data.kind === "pdf") {
    return (
      <>
        <p className="m-0 text-[12px] text-fg-secondary">
          {t(data.kind === "pdf" ? "preview.pdfHint" : "preview.mediaHint")}
        </p>
        <Thumbnail src={data.thumbnail} name={data.name} />
        {data.kind === "media" && (
          <Props
            rows={[
              [
                t("preview.prop.duration"),
                media?.durationMs ? formatDurationMs(media.durationMs) : null,
              ],
              [t("preview.prop.dimensions"), dims(media?.width ?? null, media?.height ?? null)],
              [t("preview.prop.codec"), media?.codec],
              [
                t("preview.prop.bitrate"),
                media?.bitrate ? `${Math.round(media.bitrate / 1000)} kbps` : null,
              ],
            ]}
          />
        )}
        <Props rows={base} />
      </>
    );
  }
  return (
    <>
      <p className="m-0 text-[12.5px] text-fg-secondary">{t("preview.noPreview")}</p>
      <Props rows={base} />
    </>
  );
}
