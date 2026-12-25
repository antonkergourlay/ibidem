//! Recognition and parsing of mbox envelope lines (`From <sender> <asctime date>`).
//!
//! Accepted variants (not exhaustive):
//! - `From user@example.com Sat Jan  3 01:05:34 1996` (classic, day padded with two spaces);
//! - `From 1234567890123456789@xxx Mon Jan 01 00:00:00 +0000 2024` (Gmail Takeout);
//! - `From - Mon Jan 01 00:00:00 2024` (Thunderbird);
//! - `From MAILER-DAEMON Fri Jul  8 12:08:34 2011`;
//! - numeric (`+0200`, `+05:30`) or alphabetic (`UTC`, `GMT+01:00`) time zone before/after the
//!   year, trailing comment (`(PDT)`), missing weekday, full day and month names, time without
//!   seconds, empty sender;
//! - quoted sender containing spaces (`"Jean Pierre de la Fontaine"`, Exchange DN quoted by
//!   readpst), of any length (bounded by `MAX_ENVELOPE_LINE`);
//! - RFC 2822 date (`Mon, 01 Jan 2024 00:00:00 +0000`).
//!
//! Everything is bounded: no allocation, no panic on arbitrary input.

use chrono::NaiveDate;

/// Maximum length (bytes) of an examined envelope line. Beyond it, the line is not considered
/// an envelope (avoids validating giant body lines).
pub(crate) const MAX_ENVELOPE_LINE: usize = 1024;

/// Maximum number of tokens an **unquoted** sender can occupy (beyond it, the line looks more
/// like a body sentence than an envelope).
const MAX_SENDER_TOKENS: usize = 3;

/// Maximum number of tokens to parse after the sender.
const MAX_TOKENS: usize = 12;

/// Decomposed envelope date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AscTime {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    /// Time zone offset in seconds (positive east of UTC).
    offset_secs: i64,
}

impl AscTime {
    fn to_unix(self) -> Option<i64> {
        let date = NaiveDate::from_ymd_opt(self.year, self.month, self.day)?;
        let naive = date.and_hms_opt(self.hour, self.minute, self.second)?;
        Some(naive.and_utc().timestamp() - self.offset_secs)
    }
}

/// Tells whether `rest` (content of the line after `From `, without line ending) looks like an
/// mbox envelope: `<sender> <asctime date>`.
pub(crate) fn is_envelope_rest(rest: &[u8]) -> bool {
    parse_envelope_rest(rest).is_some()
}

/// Unix UTC date carried by an envelope line. Accepts the line with or without the `From `
/// prefix (the content of [`crate::mbox::RawMessage::from_line`] works directly).
pub fn envelope_date(from_line: &str) -> Option<i64> {
    let bytes = from_line.as_bytes();
    envelope_timestamp(bytes.strip_prefix(b"From ").unwrap_or(bytes))
}

/// Byte variant of [`envelope_date`]: `rest` = content of the line after `From `.
pub(crate) fn envelope_timestamp(rest: &[u8]) -> Option<i64> {
    parse_envelope_rest(rest)?.to_unix()
}

fn parse_envelope_rest(rest: &[u8]) -> Option<AscTime> {
    if rest.len() > MAX_ENVELOPE_LINE {
        return None;
    }
    let rest_len = rest.iter().rposition(|b| *b != b'\r').map_or(0, |i| i + 1);
    let rest = rest.get(..rest_len).unwrap_or_default();
    // Quoted sender (`"Jean Pierre" …`, Exchange DN): it extends up to the closing quote,
    // spaces included; the date follows immediately.
    let trimmed = rest.trim_ascii_start();
    if let Some(quoted) = trimmed.strip_prefix(b"\"")
        && let Some(close) = memchr::memchr(b'"', quoted)
        && let Some(after) = quoted.get(close + 1..)
        && after.first().is_some_and(|b| *b == b' ' || *b == b'\t')
    {
        let mut tokens: [&[u8]; MAX_TOKENS] = [&[]; MAX_TOKENS];
        let tokens = tokenize(after, &mut tokens)?;
        return parse_date_tokens(tokens);
    }
    let mut tokens: [&[u8]; MAX_TOKENS] = [&[]; MAX_TOKENS];
    let tokens = tokenize(rest, &mut tokens)?;
    // The sender occupies 0 to MAX_SENDER_TOKENS tokens; the date follows immediately.
    (0..=MAX_SENDER_TOKENS.min(tokens.len()))
        .find_map(|start| parse_date_tokens(tokens.get(start..)?))
}

/// Splits `line` into tokens (spaces/tabs) in `slots`; `None` if there are too many.
fn tokenize<'a, 'b>(
    line: &'a [u8],
    slots: &'b mut [&'a [u8]; MAX_TOKENS],
) -> Option<&'b [&'a [u8]]> {
    let mut count = 0usize;
    for token in line
        .split(|b| *b == b' ' || *b == b'\t')
        .filter(|t| !t.is_empty())
    {
        *slots.get_mut(count)? = token;
        count += 1;
    }
    slots.get(..count)
}

/// Envelope date (asctime or RFC 2822), trailing `(…)` comment tolerated.
fn parse_date_tokens(tokens: &[&[u8]]) -> Option<AscTime> {
    let tokens = strip_trailing_comment(tokens)?;
    parse_asctime(tokens).or_else(|| parse_rfc2822(tokens))
}

/// Removes a trailing comment between parentheses (`(PDT)`, `(Paris time)`).
fn strip_trailing_comment<'a, 'b>(tokens: &'b [&'a [u8]]) -> Option<&'b [&'a [u8]]> {
    if !tokens.last().is_some_and(|t| t.ends_with(b")")) {
        return Some(tokens);
    }
    let open = tokens.iter().rposition(|t| t.starts_with(b"("))?;
    tokens.get(..open)
}

/// Parses `[weekday] month day hh:mm[:ss] [zone] year [zone]`, exact tokens.
fn parse_asctime(tokens: &[&[u8]]) -> Option<AscTime> {
    let mut idx = 0usize;
    if tokens.first().is_some_and(|t| is_weekday(t)) {
        idx += 1;
    }
    let month = month_number(tokens.get(idx)?)?;
    let day = parse_number(tokens.get(idx + 1)?, 1, 2).filter(|d| (1..=31).contains(d))?;
    let (hour, minute, second) = parse_time(tokens.get(idx + 2)?)?;
    let (year, offset_secs) = parse_year_and_zone(tokens.get(idx + 3..)?)?;
    Some(AscTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        offset_secs,
    })
}

/// Parses `[weekday,] day month year hh:mm[:ss] [zone]` (RFC 2822).
fn parse_rfc2822(tokens: &[&[u8]]) -> Option<AscTime> {
    let mut idx = 0usize;
    if tokens.first().is_some_and(|t| is_weekday(t)) {
        idx += 1;
    }
    let day = parse_number(tokens.get(idx)?, 1, 2).filter(|d| (1..=31).contains(d))?;
    let month = month_number(tokens.get(idx + 1)?)?;
    let year_token = tokens.get(idx + 2)?;
    let (hour, minute, second) = parse_time(tokens.get(idx + 3)?)?;
    let mut tail: [&[u8]; MAX_TOKENS] = [&[]; MAX_TOKENS];
    *tail.first_mut()? = year_token;
    let zone = tokens.get(idx + 4..)?;
    if zone.len() > 1 {
        return None;
    }
    for (slot, token) in tail.iter_mut().skip(1).zip(zone) {
        *slot = token;
    }
    let (year, offset_secs) = parse_year_and_zone(tail.get(..1 + zone.len())?)?;
    Some(AscTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        offset_secs,
    })
}

/// End of the date: the year (4 digits) and at most two time zones, in any order.
fn parse_year_and_zone(tail: &[&[u8]]) -> Option<(i32, i64)> {
    if tail.is_empty() || tail.len() > 3 {
        return None;
    }
    let mut year = None;
    let mut offset_secs = 0i64;
    for token in tail {
        if year.is_none()
            && let Some(y) = parse_number(token, 4, 4)
        {
            year = Some(y);
            continue;
        }
        match parse_zone(token) {
            Some(Some(offset)) => offset_secs = offset,
            Some(None) => {}
            None => return None,
        }
    }
    let year = year.filter(|y| (1900..=2999).contains(y))?;
    Some((i32::try_from(year).ok()?, offset_secs))
}

/// Day of the week in English, abbreviated or full, trailing comma tolerated.
fn is_weekday(token: &[u8]) -> bool {
    const DAYS: [&[u8]; 7] = [
        b"monday",
        b"tuesday",
        b"wednesday",
        b"thursday",
        b"friday",
        b"saturday",
        b"sunday",
    ];
    let token = token.strip_suffix(b",").unwrap_or(token);
    DAYS.iter().any(|d| matches_name(d, token))
}

/// Month in English, abbreviated (3 letters) or full.
fn month_number(token: &[u8]) -> Option<u32> {
    const MONTHS: [&[u8]; 12] = [
        b"january",
        b"february",
        b"march",
        b"april",
        b"may",
        b"june",
        b"july",
        b"august",
        b"september",
        b"october",
        b"november",
        b"december",
    ];
    let pos = MONTHS.iter().position(|m| matches_name(m, token))?;
    u32::try_from(pos + 1).ok()
}

/// `token` = the first 3 letters of `full`, or the whole of `full` (case-insensitive).
fn matches_name(full: &[u8], token: &[u8]) -> bool {
    (token.len() == 3 || token.len() == full.len())
        && full
            .get(..token.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(token))
}

/// Decimal number of `min_len` to `max_len` ASCII digits.
fn parse_number(token: &[u8], min_len: usize, max_len: usize) -> Option<u32> {
    if token.len() < min_len || token.len() > max_len || !token.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(
        token
            .iter()
            .fold(0u32, |acc, d| acc * 10 + u32::from(d - b'0')),
    )
}

fn parse_time(token: &[u8]) -> Option<(u32, u32, u32)> {
    let mut parts = token.split(|b| *b == b':');
    let hour = parse_number(parts.next()?, 1, 2).filter(|h| *h <= 23)?;
    let minute = parse_number(parts.next()?, 2, 2).filter(|m| *m <= 59)?;
    let second = match parts.next() {
        // 60: leap second, brought back to 59.
        Some(s) => parse_number(s, 2, 2).filter(|s| *s <= 60)?.min(59),
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((hour, minute, second))
}

/// Time zone: `+hhmm`/`-hhmm`/`+hh:mm`, optionally preceded by `GMT`/`UTC` (`GMT+01:00`)
/// → `Some(Some(offset))`; alphabetic abbreviation alone (`UTC`, `CEST`) → `Some(None)`
/// (ignored, UTC assumed); anything else → `None` (not an envelope).
fn parse_zone(token: &[u8]) -> Option<Option<i64>> {
    if (1..=5).contains(&token.len()) && token.iter().all(u8::is_ascii_alphabetic) {
        return Some(None);
    }
    let numeric = [b"gmt".as_slice(), b"utc"]
        .iter()
        .find_map(|p| {
            token
                .get(..p.len())
                .filter(|head| head.eq_ignore_ascii_case(p))
                .and_then(|_| token.get(p.len()..))
        })
        .unwrap_or(token);
    let (sign, digits) = numeric.split_first()?;
    if !matches!(sign, b'+' | b'-') {
        return None;
    }
    let (hours, minutes) = match digits {
        [h1, h2, b':', m1, m2] | [h1, h2, m1, m2] => (
            parse_number(&[*h1, *h2], 2, 2)?,
            parse_number(&[*m1, *m2], 2, 2)?,
        ),
        _ => return None,
    };
    if hours > 23 || minutes > 59 {
        return None;
    }
    let secs = i64::from(hours * 3600 + minutes * 60);
    Some(Some(if *sign == b'-' { -secs } else { secs }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
        NaiveDate::from_ymd_opt(y, mo, d)
            .and_then(|date| date.and_hms_opt(h, mi, s))
            .map(|n| n.and_utc().timestamp())
            .expect("valid date")
    }

    #[test]
    fn classic_envelope_with_padded_day() {
        assert_eq!(
            envelope_date("ann@example.com Sat Jan  3 01:05:34 1996"),
            Some(820_631_134)
        );
    }

    #[test]
    fn gmail_takeout_envelope_with_zone_before_year() {
        assert_eq!(
            envelope_date("1234567890123456789@xxx Mon Jan 01 00:00:00 +0000 2024"),
            Some(ts(2024, 1, 1, 0, 0, 0))
        );
    }

    #[test]
    fn thunderbird_dash_sender() {
        assert_eq!(
            envelope_date("- Mon Jan 01 00:00:00 2024"),
            Some(ts(2024, 1, 1, 0, 0, 0))
        );
    }

    #[test]
    fn mailer_daemon_envelope() {
        assert_eq!(
            envelope_date("MAILER-DAEMON Fri Jul  8 12:08:34 2011"),
            Some(ts(2011, 7, 8, 12, 8, 34))
        );
    }

    #[test]
    fn accepts_from_prefix_and_trailing_cr() {
        assert_eq!(
            envelope_date("From - Mon Jan 01 00:00:00 2024\r"),
            Some(ts(2024, 1, 1, 0, 0, 0))
        );
    }

    #[test]
    fn numeric_zone_after_year_is_applied() {
        assert_eq!(
            envelope_date("bob@example.org Tue Mar  5 10:00:00 2019 +0200"),
            Some(ts(2019, 3, 5, 8, 0, 0))
        );
    }

    #[test]
    fn alphabetic_zone_and_missing_weekday_and_seconds() {
        assert_eq!(
            envelope_date("x@y Mar 5 10:00 UTC 2019"),
            Some(ts(2019, 3, 5, 10, 0, 0))
        );
    }

    #[test]
    fn empty_sender_is_accepted() {
        assert_eq!(
            envelope_date(" Mon Jan 01 00:00:00 2024"),
            Some(ts(2024, 1, 1, 0, 0, 0))
        );
    }

    #[test]
    fn quoted_sender_with_spaces_is_accepted() {
        assert_eq!(
            envelope_date("\"Jean Pierre de la Fontaine\" Mon Jan  1 10:00:00 2024"),
            Some(ts(2024, 1, 1, 10, 0, 0))
        );
        assert_eq!(
            envelope_date(
                "\"/O=EXCHANGELABS/OU=EXCHANGE ADMINISTRATIVE GROUP (FYDIBOHF23SPDLT)/CN=RECIPIENTS/CN=ABC\" Mon Jan  1 10:00:00 2024"
            ),
            Some(ts(2024, 1, 1, 10, 0, 0))
        );
        assert_eq!(
            envelope_date("\"John Smith\" Mon Jan  1 10:00:00 2024"),
            Some(ts(2024, 1, 1, 10, 0, 0))
        );
    }

    #[test]
    fn rfc2822_dates_and_zone_variants() {
        let cases = [
            (
                "a@x Mon, 01 Jan 2024 00:00:00 +0000",
                ts(2024, 1, 1, 0, 0, 0),
            ),
            ("a@x 1 Jan 2024 10:00 +0100", ts(2024, 1, 1, 9, 0, 0)),
            (
                "a@x Mon Jan  1 10:00:00 2024 +05:30",
                ts(2024, 1, 1, 4, 30, 0),
            ),
            (
                "a@x Mon Jan  1 10:00:00 GMT+01:00 2024",
                ts(2024, 1, 1, 9, 0, 0),
            ),
            (
                "a@x Mon Jan  1 10:00:00 2024 -0700 (PDT)",
                ts(2024, 1, 1, 17, 0, 0),
            ),
            (
                "a@x Mon Jan  1 10:00:00 2024 (Paris time)",
                ts(2024, 1, 1, 10, 0, 0),
            ),
            (
                "a@x Monday January  1 10:00:00 2024",
                ts(2024, 1, 1, 10, 0, 0),
            ),
        ];
        for (line, expected) in cases {
            assert_eq!(envelope_date(line), Some(expected), "{line}");
        }
    }

    #[test]
    fn body_lines_are_rejected() {
        for line in [
            "here on, everything is different.",
            "the desk of the president",
            "Mon Jan 01 2024",
            "a b c d e Mon Jan 01 00:00:00 2024",
            "x@y Mon Foo 01 00:00:00 2024",
            "x@y Mon Jan 32 00:00:00 2024",
            "x@y Mon Jan 01 24:00:00 2024",
            "x@y Mon Jan 01 00:00:00 1800",
            "x@y Mon Jan 01 00:00:00 2024 and some more words here",
            "\"a b c d e\" words then Mon Jan 01 00:00:00 2024",
            "x@y Mon Jan 01 00:00:00 2024 (unclosed",
            "x@y Mon Jan 01 00:00:00 2024 +5:30",
            "x@y Mon Janu 01 00:00:00 2024",
            "x@y Mon, 01 Jan 2024 00:00:00 +0000 extra",
            "",
        ] {
            assert!(
                !is_envelope_rest(line.as_bytes()),
                "line wrongly accepted: {line:?}"
            );
            assert_eq!(envelope_date(line), None);
        }
    }

    #[test]
    fn rejects_oversized_line() {
        let mut line = "x@y Mon Jan 01 00:00:00 2024".to_owned();
        line.push_str(&" ".repeat(MAX_ENVELOPE_LINE));
        assert!(!is_envelope_rest(line.as_bytes()));
    }

    #[test]
    fn invalid_calendar_date_is_envelope_without_timestamp() {
        // February 31: valid envelope structure, unrepresentable date.
        assert!(is_envelope_rest(b"x@y Mon Feb 31 00:00:00 2024"));
        assert_eq!(envelope_date("x@y Mon Feb 31 00:00:00 2024"), None);
    }

    #[test]
    fn arbitrary_bytes_never_panic() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..5_000 {
            let mut buf = Vec::with_capacity(64);
            for _ in 0..(state % 64) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                buf.push(b" 0123456789:+-MonJanFeb\r\xff"[(state % 25) as usize]);
            }
            let _ = is_envelope_rest(&buf);
            let _ = envelope_date(&String::from_utf8_lossy(&buf));
        }
    }
}
