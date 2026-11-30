import { Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { type DeletionJobStatus, api } from "../lib/ipc";
import { tx } from "../lib/messages";
import type { NavPage } from "./AppHeader";
import { Button } from "./ui/Button";
import { Collapse } from "./ui/Collapse";
import { AlertBanner } from "./ui/Feedback";

interface AppStatusBannersProps {
  showPartial: boolean;
  partialMessage?: string;
  activeBgJobs: DeletionJobStatus[];
  onGoSettings: (page: NavPage) => void;
  onDismissPartial: () => void;
}

export function AppStatusBanners({
  showPartial,
  partialMessage,
  activeBgJobs,
  onGoSettings,
  onDismissPartial,
}: AppStatusBannersProps) {
  const { t } = useTranslation();
  return (
    <>
      <Collapse open={showPartial && Boolean(partialMessage)}>
        {partialMessage && (
          <AlertBanner
            tone="warning"
            action={
              <div className="flex items-center gap-1.5">
                <Button size="sm" onClick={() => onGoSettings("settings")}>
                  {t("app.configureService")}
                </Button>
                <Button size="sm" variant="ghost" onClick={onDismissPartial}>
                  {t("common.hide")}
                </Button>
              </div>
            }
          >
            {tx(partialMessage)}
          </AlertBanner>
        )}
      </Collapse>

      <Collapse open={activeBgJobs.length > 0}>
        <div className="flex flex-col gap-2">
          {activeBgJobs.map((job) => (
            <AlertBanner
              key={job.jobId}
              tone="info"
              action={
                <Button
                  size="sm"
                  variant="danger"
                  onClick={() => api.cancelDeletionJob(job.jobId).catch(() => {})}
                >
                  {t("common.cancel")}
                </Button>
              }
            >
              <span className="inline-flex items-center gap-1.5">
                <Trash2 size={13} aria-hidden="true" />
                {t("app.emptying", { completed: job.completedItems, total: job.totalItems })}
              </span>
            </AlertBanner>
          ))}
        </div>
      </Collapse>
    </>
  );
}
