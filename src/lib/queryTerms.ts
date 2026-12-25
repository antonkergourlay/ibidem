// `tag:` / `folder:` terms of a query, read like the Rust lexer (`query::lexer`): used by the mock
// and by the query dialog of dynamic folders (self reference shown before saving).

// Query lexer (`query::lexer`, Rust): straight or typographic quotation marks.
const OPEN_QUOTES = ['"', "“", "«", "„"];
const CLOSE_QUOTES = ['"', "”", "»", "“"];
const OPERATORS = new Set([
  "from", "to", "cc", "bcc", "subject", "body", "filename", "label", "has", "is", "in",
  "before", "after", "older_than", "newer_than", "larger", "smaller", "thread", "tag", "folder",
]);
// `char::is_whitespace` (Rust): Unicode White_Space property.
const WHITESPACE = /^\p{White_Space}$/u;
const isWhitespace = (c: string): boolean => WHITESPACE.test(c);
const isQuote = (c: string): boolean => OPEN_QUOTES.includes(c) || CLOSE_QUOTES.includes(c);
const isDelimiter = (c: string): boolean => isWhitespace(c) || "(){}|".includes(c) || isQuote(c);
/** `str::trim` (Rust): leading and trailing Unicode whitespace. */
const rustTrim = (s: string): string => s.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");

/** `phrase_end` (Rust): position after the phrase opened at `open` (end of input if unclosed). */
function phraseEnd(chars: readonly string[], open: number): number {
  for (let j = open + 1; j < chars.length; j++) if (CLOSE_QUOTES.includes(chars[j] ?? "")) return j + 1;
  return chars.length;
}

interface TermSpan {
  field: string;
  value: string;
  /** Position of the value (phrase included) in code points. */
  start: number;
  end: number;
}

/**
 * Terms with a known operator of a query (`field:value`), following the lexer rules: phrases,
 * values of other operators, negation and parentheses. Values are trimmed.
 */
function scanTerms(chars: readonly string[]): TermSpan[] {
  const len = chars.length;
  const spans: TermSpan[] = [];
  let i = 0;
  while (i < len) {
    const c = chars[i] ?? "";
    if (isWhitespace(c) || (isDelimiter(c) && !OPEN_QUOTES.includes(c))) {
      i++;
      continue;
    }
    if (OPEN_QUOTES.includes(c)) {
      i = phraseEnd(chars, i);
      continue;
    }
    // Word (possibly `field:` immediately followed by its value).
    const start = i;
    let field: string | null = null;
    while (i < len && !isDelimiter(chars[i] ?? "")) {
      if (chars[i] === ":") {
        const name = chars.slice(start, i).join("").replace(/^-+/, "").toLowerCase();
        field = OPERATORS.has(name) ? name : null;
        i++;
        break;
      }
      i++;
    }
    if (field === null) {
      // Word without a known operator: any colon stays inside the word.
      while (i < len && !isDelimiter(chars[i] ?? "")) i++;
      continue;
    }
    // Value: a phrase, or a word read as is (colons included) up to the delimiter.
    const valueStart = i;
    let value: string;
    let valueEnd: number;
    if (i < len && OPEN_QUOTES.includes(chars[i] ?? "")) {
      const end = phraseEnd(chars, i);
      const close = end > i + 1 && end <= len && CLOSE_QUOTES.includes(chars[end - 1] ?? "") ? end - 1 : end;
      value = chars.slice(i + 1, Math.max(close, i + 1)).join("");
      valueEnd = end;
    } else {
      while (i < len && !isDelimiter(chars[i] ?? "")) i++;
      value = chars.slice(valueStart, i).join("");
      valueEnd = i;
    }
    i = valueEnd;
    spans.push({ field, value: rustTrim(value), start: valueStart, end: valueEnd });
  }
  return spans;
}

/** Non-empty values of the `tag:` / `folder:` terms of a query (negated ones included). */
export function annotationTermValues(input: string, operator: "tag" | "folder"): string[] {
  return scanTerms(Array.from(input))
    .filter((t) => t.field === operator && t.value !== "")
    .map((t) => t.value);
}

/**
 * Port of `query::rename_annotation_term` (Rust): rewrites the `tag:<old>` / `folder:<old>` terms
 * (case and surrounding whitespace ignored) as `tag:"<new>"` / `folder:"<new>"`, following the lexer
 * rules (phrases, values of other operators, negation and parentheses preserved). `null` when no
 * term refers to `old`.
 */
export function renameAnnotationTerm(input: string, operator: "tag" | "folder", old: string, next: string): string | null {
  const wanted = rustTrim(old).toLowerCase();
  const chars = Array.from(input);
  const spans = scanTerms(chars).filter((t) => t.field === operator && t.value !== "" && t.value.toLowerCase() === wanted);
  if (spans.length === 0) return null;
  let out = "";
  let last = 0;
  for (const { start, end } of spans) {
    out += chars.slice(last, start).join("") + `"${rustTrim(next)}"`;
    last = end;
  }
  return out + chars.slice(last).join("");
}

/** Maximum length of the query of a dynamic folder (`annotations::MAX_QUERY_CHARS`, in characters). */
export const MAX_QUERY_CHARS = 2000;

/**
 * True if a `folder:` term of `query` (negated or not) designates `folder` by its name (case and
 * Unicode normalization ignored) or its id: the backend refuses such a dynamic query
 * (`dynamic_folder_self_reference`).
 */
export function queryReferencesFolder(query: string, folder: { id: string; name: string }): boolean {
  const wanted = sameName(folder.name);
  return annotationTermValues(query, "folder").some((value) => value === folder.id || sameName(value) === wanted);
}

function sameName(name: string): string {
  return rustTrim(name).normalize("NFC").toLowerCase();
}
