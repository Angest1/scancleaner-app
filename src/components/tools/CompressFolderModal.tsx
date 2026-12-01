import { listen } from "@tauri-apps/api/event";
import { Archive } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatSeconds } from "../../lib/format";
import {
  type CompressPreview,
  type CompressProgress,
  type CompressResult,
  nativeToolsApi,
} from "../../lib/ipcNativeTools";
import { tx } from "../../lib/messages";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { CheckRow } from "../ui/FormFields";
import { Modal } from "../ui/Modal";
import { ScanProgressBar } from "../ui/ScanProgressBar";

interface CompressFolderModalProps {
  path: string;
  onClose: () => void;
}

type Stage = "loading" | "preview" | "running" | "done" | "refused";

/** Preview with the allocated size of the index, confirmation, and a cancelable run. */
export function CompressFolderModal({ path, onClose }: CompressFolderModalProps) {
  const { t } = useTranslation();
  const [stage, setStage] = useState<Stage>("loading");
  const [preview, setPreview] = useState<CompressPreview | null>(null);
  const [result, setResult] = useState<CompressResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<CompressProgress | null>(null);
  const [understood, setUnderstood] = useState(false);
  const [after, setAfter] = useState<number | null>(null);
  // Closing while it runs hides the window but not the job: it stays reachable, with Cancel.
  const [minimized, setMinimized] = useState(false);

  useEffect(() => {
    let live = true;
    nativeToolsApi
      .compressPreview(path)
      .then((p) => {
        if (!live) return;
        setPreview(p);
        setStage("preview");
      })
      .catch((e) => {
        if (!live) return;
        setError(tx(e));
        setStage("refused");
      });
    return () => {
      live = false;
    };
  }, [path]);

  useEffect(() => {
    if (stage !== "running") return;
    let off: (() => void) | undefined;
    let live = true;
    void listen<CompressProgress>("native-compress-progress", (ev) => {
      if (live && ev.payload.path === path) setProgress(ev.payload);
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    });
    return () => {
      live = false;
      off?.();
    };
  }, [stage, path]);

  const run = () => {
    setStage("running");
    setMinimized(false);
    setProgress(null);
    nativeToolsApi
      .compressExecute(path)
      .then((r) => {
        setResult(r);
        setAfter(r.afterBytes);
        setStage("done");
      })
      .catch((e) => {
        setError(tx(e));
        setStage("refused");
      });
  };

  const measure = () => {
    void nativeToolsApi.compressMeasure(path).then((bytes) => bytes !== null && setAfter(bytes));
  };

  const running = stage === "running";
  if (running && minimized) {
    return (
      <output
        aria-live="polite"
        className="fixed bottom-4 right-4 z-100 flex items-center gap-3 rounded-[12px] bg-tile border border-border-default px-3.5 py-2.5 text-[12.5px] text-fg-primary"
        style={{ boxShadow: "var(--shadow-floating)" }}
      >
        <span>
          {progress?.phase === "indexing"
            ? t("nativeTools.compress.indexing")
            : t("nativeTools.compress.running", { time: formatSeconds(progress?.elapsedMs ?? 0) })}
        </span>
        <Button size="sm" onClick={() => setMinimized(false)}>
          {t("nativeTools.compress.restore")}
        </Button>
        <Button size="sm" onClick={() => void nativeToolsApi.compressCancel()}>
          {t("common.cancel")}
        </Button>
      </output>
    );
  }
  const before = result?.beforeBytes ?? preview?.allocatedBytes ?? 0;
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
          <Button onClick={() => void nativeToolsApi.compressCancel()}>{t("common.cancel")}</Button>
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
                size: formatBytes(preview.allocatedBytes),
              })}
            </p>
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
              {progress?.phase === "indexing"
                ? t("nativeTools.compress.indexing")
                : t("nativeTools.compress.running", {
                    time: formatSeconds(progress?.elapsedMs ?? 0),
                  })}
            </span>
          </div>
        )}
        {stage === "done" && result && (
          <>
            <AlertBanner
              tone={result.status === "completed" ? "success" : "warning"}
              action={
                after === null ? (
                  <Button size="sm" onClick={measure}>
                    {t("nativeTools.compress.measure")}
                  </Button>
                ) : undefined
              }
            >
              {t(`nativeTools.compress.status.${result.status}`)}
              {result.detail ? ` ${tx(result.detail)}` : ""}
            </AlertBanner>
            <dl className="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
              <dt>{t("nativeTools.compress.before")}</dt>
              <dd className="m-0 text-fg-primary">{formatBytes(before)}</dd>
              <dt>{t("nativeTools.compress.after")}</dt>
              <dd className="m-0 text-fg-primary">
                {after === null ? t("nativeTools.compress.afterPending") : formatBytes(after)}
              </dd>
            </dl>
          </>
        )}
      </div>
    </Modal>
  );
}
