// Export of messages (v0.7): file name proposed by the "Save as" dialog (opened on the Rust side,
// which sanitises it again).

import type { ExportFormat } from "../api/types";
import { tn } from "../i18n";
import { safeFileName } from "./attachments";

const EXTENSION: Readonly<Record<ExportFormat, string>> = { mbox: "mbox", eml_zip: "zip" };

/**
 * Safe file name for an export of `base` (folder name, selection name): no path, no forbidden
 * character (`safeFileName`), with the extension of the format unless it is already there.
 */
export function exportFileName(base: string, format: ExportFormat): string {
  const ext = EXTENSION[format];
  const name = safeFileName(base, "messages");
  return name.toLowerCase().endsWith(`.${ext}`) ? name : `${name}.${ext}`;
}

/** Base name of an export of selected messages ("3 messages"). */
export function exportSelectionName(count: number): string {
  return tn("export.selectionName", count);
}
