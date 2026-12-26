import { Fragment, type KeyboardEvent, type ReactNode } from "react";
import { t } from "../i18n";
import { sourceData, splitRefs, sourceText, type SourceInfo } from "../lib/citations";
import "./SourcedText.css";

/**
 * A line whose references (`[M3]`) are short numbers that open the email. An unknown one is not
 * shown. Around the lines, `onCopy={copyWithSources}` gives the sources in words to what is copied.
 */
export function SourcedText<S extends SourceInfo & { reference: string }>({ text, sources, onOpen }: { text: string; sources: readonly S[]; onOpen: (source: S) => void }): ReactNode {
  return splitRefs(text).map((piece, i) => {
    if (typeof piece === "string") return <Fragment key={i}>{piece}</Fragment>;
    return piece.map((ref) => {
      const source = sources.find((s) => s.reference === ref);
      if (!source) return null;
      const open = () => onOpen(source);
      const onKeyDown = (e: KeyboardEvent) => {
        if (e.key !== "Enter" && e.key !== " ") return;
        e.preventDefault();
        e.stopPropagation();
        open();
      };
      const full = sourceText(source).slice(1, -1);
      // Not a <button>: WebKit leaves its text out of a selection.
      return (
        <Fragment key={ref}>
          {" "}
          <span role="button" tabIndex={0} className="source-ref" {...sourceData(source)} data-testid="source-ref" title={full} aria-label={t("source.open", { source: full })} onClick={open} onKeyDown={onKeyDown}>
            [{ref.slice(1)}]
          </span>
        </Fragment>
      );
    });
  });
}
