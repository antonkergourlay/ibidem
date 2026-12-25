//! Bounded text accumulator shared by the format readers.

use std::time::Instant;

/// Number of [`Sink::tick`] calls between two clock readings.
const TICKS_PER_CLOCK_CHECK: u32 = 4096;

/// Accumulates extracted text up to a byte limit and a deadline.
///
/// - `\r\n` and a lone `\r` become `\n` (as do U+2028 and U+2029); other control characters
///   (except `\t` and `\n`) are dropped, and so are the invisible format characters that can
///   hide or reorder text (bidi controls, zero-width characters, tag characters, variation
///   selectors: `mcp::sanitize::is_smuggling_char`).
/// - Once the limit or the deadline is reached, the sink is "stopped": further text is ignored
///   and `truncated` is set. Readers poll [`Sink::stopped`] to end their loops early. A
///   structural bound marks the text truncated without stopping it ([`Sink::mark_truncated`]).
/// - Readers that meet text the reader of the document does not see (hidden runs, invisible
///   render modes) call [`Sink::mark_hidden`].
pub(crate) struct Sink {
    out: String,
    max: usize,
    deadline: Instant,
    stopped: bool,
    truncated: bool,
    hidden: bool,
    invisible_removed: bool,
    last_was_cr: bool,
    ticks: u32,
}

impl Sink {
    pub(crate) fn new(max: usize, deadline: Instant) -> Self {
        Sink {
            out: String::new(),
            max,
            deadline,
            stopped: false,
            truncated: false,
            hidden: false,
            invisible_removed: false,
            last_was_cr: false,
            ticks: 0,
        }
    }

    /// `true` once the limit or the deadline was reached.
    pub(crate) fn stopped(&self) -> bool {
        self.stopped
    }

    /// Deadline of the extraction.
    pub(crate) fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Stops the sink (limit or deadline): further text is ignored.
    fn stop(&mut self) {
        self.stopped = true;
        self.truncated = true;
    }

    /// Notes that the document holds text its reader does not see.
    pub(crate) fn mark_hidden(&mut self) {
        self.hidden = true;
    }

    pub(crate) fn hidden(&self) -> bool {
        self.hidden
    }

    /// `true` if invisible format characters were dropped.
    pub(crate) fn invisible_removed(&self) -> bool {
        self.invisible_removed
    }

    /// Counts a unit of work; reads the clock every [`TICKS_PER_CLOCK_CHECK`] calls and stops
    /// the sink past the deadline. Returns [`Sink::stopped`].
    pub(crate) fn tick(&mut self) -> bool {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(TICKS_PER_CLOCK_CHECK) {
            self.check_clock();
        }
        self.stopped
    }

    /// Reads the clock now (between coarse steps such as PDF pages).
    pub(crate) fn check_clock(&mut self) -> bool {
        if !self.stopped && Instant::now() >= self.deadline {
            log::debug!("attachment text extraction stopped by the time budget");
            self.stop();
        }
        self.stopped
    }

    /// Marks the text as incomplete (a structural bound was reached) without stopping.
    pub(crate) fn mark_truncated(&mut self) {
        self.truncated = true;
    }

    pub(crate) fn push_str(&mut self, text: &str) {
        for c in text.chars() {
            if self.stopped {
                return;
            }
            self.push_char(c);
        }
    }

    pub(crate) fn push_char(&mut self, c: char) {
        if self.stopped {
            return;
        }
        let c = match c {
            '\r' | '\u{2028}' | '\u{2029}' => {
                self.last_was_cr = true;
                '\n'
            }
            '\n' if self.last_was_cr => {
                self.last_was_cr = false;
                return;
            }
            '\n' | '\t' => {
                self.last_was_cr = false;
                c
            }
            c if c.is_control() => {
                self.last_was_cr = false;
                return;
            }
            c if crate::mcp::sanitize::is_smuggling_char(c) => {
                self.last_was_cr = false;
                self.invisible_removed = true;
                return;
            }
            c => {
                self.last_was_cr = false;
                c
            }
        };
        if self.out.len() + c.len_utf8() > self.max {
            self.stop();
            return;
        }
        self.out.push(c);
    }

    /// Line break, unless the text is empty or already ends with one (trailing tabs and spaces
    /// of the line are removed).
    pub(crate) fn newline(&mut self) {
        if self.stopped {
            return;
        }
        let end = self.out.trim_end_matches([' ', '\t']).len();
        self.out.truncate(end);
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.push_char('\n');
        }
    }

    /// Separator (tab), unless the text is empty or already ends with whitespace.
    pub(crate) fn tab(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with(['\n', '\t', ' ']) {
            self.push_char('\t');
        }
    }

    /// Space, unless the text is empty or already ends with whitespace.
    pub(crate) fn space(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with(['\n', '\t', ' ']) {
            self.push_char(' ');
        }
    }

    /// Final text (trailing whitespace removed) and the `truncated` flag.
    pub(crate) fn finish(self) -> (String, bool) {
        let mut out = self.out;
        let end = out.trim_end().len();
        out.truncate(end);
        (out, self.truncated)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn sink(max: usize) -> Sink {
        Sink::new(max, Instant::now() + Duration::from_secs(60))
    }

    #[test]
    fn line_endings_and_controls_are_normalised() {
        let mut s = sink(1000);
        s.push_str("a\r\nb\rc\nd\u{0}e\u{7}\tf");
        assert_eq!(s.finish(), ("a\nb\nc\nde\tf".to_string(), false));
    }

    #[test]
    fn invisible_format_characters_are_dropped() {
        let mut s = sink(1000);
        // Bidi override and isolate, zero-width space, tag characters, a variation selector.
        s.push_str(
            "Invoice\u{202E}gpj.exe\u{202C} pa\u{200B}y\u{E0041}\u{E0042}ment\u{FE01}\u{2028}x",
        );
        assert!(s.invisible_removed());
        assert_eq!(s.finish().0, "Invoicegpj.exe payment\nx");
    }

    #[test]
    fn a_structural_bound_flags_the_text_without_stopping_it() {
        let mut s = sink(1000);
        s.mark_truncated();
        assert!(!s.stopped());
        s.push_str("kept");
        s.mark_hidden();
        assert!(s.hidden());
        assert_eq!(s.finish(), ("kept".to_string(), true));
    }

    #[test]
    fn crlf_split_across_pushes_is_one_line_break() {
        let mut s = sink(1000);
        s.push_str("a\r");
        s.push_str("\nb");
        assert_eq!(s.finish().0, "a\nb");
    }

    #[test]
    fn limit_cuts_on_a_character_boundary_and_stops() {
        let mut s = sink(5);
        s.push_str("ab\u{e9}\u{e9}");
        assert!(s.stopped());
        s.push_str("zz");
        assert_eq!(s.finish(), ("ab\u{e9}".to_string(), true));
    }

    #[test]
    fn separators_are_not_repeated() {
        let mut s = sink(100);
        s.newline();
        s.tab();
        s.push_str("a");
        s.newline();
        s.newline();
        s.tab();
        s.push_str("b");
        s.tab();
        s.space();
        assert_eq!(s.finish().0, "a\nb");
    }

    #[test]
    fn past_deadline_stops_at_the_next_clock_check() {
        let mut s = Sink::new(100, Instant::now());
        assert!(s.check_clock());
        s.push_str("ignored");
        assert_eq!(s.finish(), (String::new(), true));
    }
}
