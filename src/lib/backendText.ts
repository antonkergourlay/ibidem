// English constants that the backend writes in the place of mail content (docs/messages.md, "Other
// constants"): translated here, since they are part of the message and have no code.

import { t } from "../i18n";

const UNREADABLE_SUBJECT = "(unreadable message)";
const TRUNCATION_MARKER = "[… content truncated …]";
const HTML_MARKER_END = `<p>${TRUNCATION_MARKER}</p>`;

/** Subject shown for a message: "(no subject)" when there is none. */
export function displaySubject(subject: string): string {
  const s = subject.trim();
  return s === UNREADABLE_SUBJECT ? t("list.unreadable") : s || t("list.noSubject");
}

/** Text or HTML body with the marker of a cut body, if it ends with one, translated. */
export function translateCutBody(body: string): string {
  if (body.endsWith(TRUNCATION_MARKER)) return body.slice(0, -TRUNCATION_MARKER.length) + t("reader.cut");
  if (body.endsWith(HTML_MARKER_END)) return `${body.slice(0, -HTML_MARKER_END.length)}<p>${t("reader.cut")}</p>`;
  return body;
}
