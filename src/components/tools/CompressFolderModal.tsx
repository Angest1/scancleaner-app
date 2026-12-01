import { Archive } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useCompressFolder } from "../../hooks/useCompressFolder";
import { formatBytes, formatSeconds } from "../../lib/format";
import { tx } from "../../lib/messages";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { CheckRow } from "../ui/FormFields";
import { Modal } from "../ui/Modal";
import { ScanProgressBar } from "../ui/ScanProgressBar";

/**
 * Preview with the real size on the disk, confirmation, and a cancelable run. It lives outside
 * the pages (see `CompressProvider`), so changing page does not lose Cancel or the result.
 */
export function CompressFolderModal() {
  const { t } = useTranslation();
  const c = useCompressFolder();
  const s = c.session;
  if (!s) return null;
  const { path, stage, preview, result, error, progress, understood } = s;
  const onClose = c.close;
  const run = c.run;
  const setUnderstood = c.setUnderstood;
  const setMinimized = (m: boolean) => (m ? c.minimize() : c.restore());

  const running = stage === "running";
  if (running && s.minimized) {
    return (
      <output
        aria-live="polite"
        className="fixed bottom-4 right-4 z-100 flex items-center gap-3 rounded-[12px] bg-tile border border-border-default px-3.5 py-2.5 text-[12.5px] text-fg-primary"
        style={{ boxShadow: "var(--shadow-floating)" }}
      >
        <span>
          {progress?.phase === "measuring"
            ? t("nativeTools.compress.measuring")
            : t("nativeTools.compress.running", { time: formatSeconds(progress?.elapsedMs ?? 0) })}
        </span>
        <Button size="sm" onClick={() => setMinimized(false)}>
          {t("nativeTools.compress.restore")}
        </Button>
        <Button size="sm" onClick={c.cancel}>
          {t("common.cancel")}
        </Button>
      </output>
    );
  }
  const size = (bytes: number | null | undefined) =>
    bytes === null || bytes === undefined
      ? t("nativeTools.compress.sizeUnavailable")
      : formatBytes(bytes);
  return (
    <Modal
      title={t("nativeTools.compress.title")}
      onClose={running ? () => setMinimized(true) : onClose}
      footer={
        stage === "preview" ? (
          <>
            <Button onClick={onClose}>{t("common.cancel")}</Button>
            <Button variant="warning" disabled={!understood} onClick={run}>
              <Archive size={14} aria-hidden="true" />
              {t("nativeTools.compress.confirm")}
            </Button>
          </>
        ) : running ? (
          <Button onClick={c.cancel}>{t("common.cancel")}</Button>
        ) : (
          <Button variant="primary" onClick={onClose}>
            {t("common.close")}
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-3.5 text-[12.5px] text-fg-secondary">
        <p className="m-0 break-all font-mono text-fg-primary">{path}</p>
        {stage === "loading" && <p className="m-0">{t("nativeTools.compress.checking")}</p>}
        {stage === "refused" && <AlertBanner tone="danger">{error}</AlertBanner>}
        {stage === "preview" && preview && (
          <>
            <p className="m-0">
              {t("nativeTools.compress.summary", {
                count: preview.files,
                size: size(preview.allocatedBytes),
              })}
            </p>
            <p className="m-0">{t("nativeTools.compress.indexNote")}</p>
            <AlertBanner tone="warning">{t("nativeTools.compress.tradeoff")}</AlertBanner>
            <CheckRow
              label={t("nativeTools.compress.understood")}
              checked={understood}
              onChange={setUnderstood}
            />
          </>
        )}
        {running && (
          <div className="flex flex-col gap-2" aria-live="polite">
            <ScanProgressBar progress={null} />
            <span>
              {progress?.phase === "measuring"
                ? t("nativeTools.compress.measuring")
                : t("nativeTools.compress.running", {
                    time: formatSeconds(progress?.elapsedMs ?? 0),
                  })}
            </span>
          </div>
        )}
        {stage === "done" && result && (
          <>
            <AlertBanner tone={result.status === "completed" ? "success" : "warning"}>
              {t(`nativeTools.compress.status.${result.status}`)}
              {result.detail ? ` ${tx(result.detail)}` : ""}
            </AlertBanner>
            <dl className="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
              <dt>{t("nativeTools.compress.before")}</dt>
              <dd className="m-0 text-fg-primary">{size(result.beforeBytes)}</dd>
              <dt>{t("nativeTools.compress.after")}</dt>
              <dd className="m-0 text-fg-primary">{size(result.afterBytes)}</dd>
            </dl>
          </>
        )}
      </div>
    </Modal>
  );
}
