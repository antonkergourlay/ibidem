import type { UnreadFile } from "../api";
import { t, tn } from "../i18n";
import { useLang } from "../store";

/** Longest list of names; the others are counted. */
const MAX_NAMES = 6;

/** Attached files that a summary leaves out because the app cannot read them; pictures are only counted. */
export function UnreadFiles({ files }: { files: readonly UnreadFile[] }) {
  useLang();
  if (files.length === 0) return null;
  const documents = files.filter((f) => f.reason !== "picture");
  const names = documents.slice(0, MAX_NAMES).map((f) => t(f.reason === "scan" ? "files.unread.scan" : "files.unread.format", { name: f.name }));
  const more = documents.length - names.length;
  if (more > 0) names.push(tn("files.unread.more", more));
  const pictures = files.length - documents.length;
  if (pictures > 0) names.push(tn("files.unread.pictures", pictures));
  return (
    <p className="chat-note" data-testid="unread-files">
      {t("files.unread", { files: names.join(", ") })}
    </p>
  );
}
