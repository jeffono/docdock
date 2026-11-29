import { t } from "../../i18n";
import type { BackfillReport } from "../../ipc";

/** Keep successful runs brief, but never hide a skipped editor or a conflict. */
export function backfillNotice(report: BackfillReport): string {
  return [
    t("dates.updated", { count: report.updated }),
    report.skipped ? t("dates.skipped", { count: report.skipped }) : "",
    report.conflicted ? t("dates.conflicted", { count: report.conflicted }) : "",
  ]
    .filter(Boolean)
    .join(" ");
}
