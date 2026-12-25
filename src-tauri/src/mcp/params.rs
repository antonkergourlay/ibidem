//! Lenient, bounded parsing of tool arguments. Every failure is an `invalid_argument` tool error
//! naming the parameter and the allowed range (MCP: input validation errors are tool execution
//! errors, not protocol errors). Integers also accept a string of decimal digits (models send
//! `"limit": "20"`); floats are refused. Unknown fields are ignored.

use serde_json::{Map, Value};

use super::policy::ToolError;

/// Arguments of one call.
pub struct Args<'a> {
    map: &'a Map<String, Value>,
}

/// Integer of a JSON value: an integer, or a string of ASCII digits with an optional `-`.
fn integer_of(value: &Value) -> Option<i128> {
    match value {
        Value::Number(n) => n
            .as_i64()
            .map(i128::from)
            .or_else(|| n.as_u64().map(i128::from)),
        Value::String(s) => {
            let t = s.trim();
            let digits = t.strip_prefix('-').unwrap_or(t);
            if digits.is_empty() || digits.len() > 30 || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            t.parse::<i128>().ok()
        }
        _ => None,
    }
}

impl<'a> Args<'a> {
    pub fn new(map: &'a Map<String, Value>) -> Self {
        Args { map }
    }

    fn get(&self, name: &str) -> Option<&'a Value> {
        self.map.get(name).filter(|v| !v.is_null())
    }

    /// Whether the argument is given (and not null).
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Optional string, at most `max` characters.
    pub fn opt_str(&self, name: &str, max: usize) -> Result<Option<&'a str>, ToolError> {
        match self.get(name) {
            None => Ok(None),
            Some(Value::String(s)) if s.chars().count() <= max => Ok(Some(s.as_str())),
            Some(Value::String(_)) => Err(ToolError::invalid(format!(
                "Parameter '{name}' is longer than {max} characters. Shorten it and retry."
            ))),
            Some(_) => Err(ToolError::invalid(format!(
                "Parameter '{name}' must be a string. Fix the argument and retry."
            ))),
        }
    }

    /// Required non-empty string, at most `max` characters.
    pub fn req_str(&self, name: &str, max: usize) -> Result<&'a str, ToolError> {
        match self.opt_str(name, max)? {
            Some(s) if !s.trim().is_empty() => Ok(s),
            _ => Err(ToolError::invalid(format!(
                "Parameter '{name}' is required. Pass it and retry."
            ))),
        }
    }

    /// Optional integer in `min..=max`, refused outside it.
    pub fn opt_int(&self, name: &str, min: i128, max: i128) -> Result<Option<i128>, ToolError> {
        let Some(value) = self.get(name) else {
            return Ok(None);
        };
        match integer_of(value) {
            Some(n) if (min..=max).contains(&n) => Ok(Some(n)),
            _ => Err(ToolError::invalid(format!(
                "Parameter '{name}' must be an integer from {min} to {max}. Fix the argument and \
                 retry."
            ))),
        }
    }

    /// Optional integer clamped into `min..=max` (only negative or non-integer values are
    /// refused); returns the value actually used.
    pub fn clamped(&self, name: &str, default: u64, min: u64, max: u64) -> Result<u64, ToolError> {
        let Some(value) = self.get(name) else {
            return Ok(default);
        };
        match integer_of(value) {
            Some(n) if n >= 0 => Ok(u64::try_from(n).unwrap_or(u64::MAX).clamp(min, max)),
            _ => Err(ToolError::invalid(format!(
                "Parameter '{name}' must be a positive integer (values are clamped to {min}..{max}). \
                 Fix the argument and retry."
            ))),
        }
    }

    /// Required message id (non-negative integer fitting in u64).
    pub fn id(&self, name: &str) -> Result<u64, ToolError> {
        let value = self.get(name).ok_or_else(|| {
            ToolError::invalid(format!(
                "Parameter '{name}' is required (a message id from search_messages). Pass it and \
                 retry."
            ))
        })?;
        integer_of(value)
            .and_then(|n| u64::try_from(n).ok())
            .ok_or_else(|| {
                ToolError::invalid(format!(
                    "Parameter '{name}' must be a non-negative integer message id. Use the ids \
                     returned by search_messages."
                ))
            })
    }

    /// Required list of message ids: 1 to `max` distinct ids after deduplication.
    pub fn ids(&self, name: &str, max: usize) -> Result<Vec<u64>, ToolError> {
        let bad = || {
            ToolError::invalid(format!(
                "Parameter '{name}' must be a non-empty array of at most {max} message ids \
                 (non-negative integers). Fix the argument and retry."
            ))
        };
        let Some(Value::Array(items)) = self.get(name) else {
            return Err(bad());
        };
        let mut ids: Vec<u64> = Vec::with_capacity(items.len().min(max));
        for item in items {
            let id = integer_of(item)
                .and_then(|n| u64::try_from(n).ok())
                .ok_or_else(bad)?;
            if !ids.contains(&id) {
                ids.push(id);
                if ids.len() > max {
                    return Err(bad());
                }
            }
        }
        if ids.is_empty() {
            return Err(bad());
        }
        Ok(ids)
    }

    /// Optional list of non-empty strings: at most `max` entries of at most `max_chars` each.
    pub fn str_list(
        &self,
        name: &str,
        max: usize,
        max_chars: usize,
    ) -> Result<Vec<String>, ToolError> {
        let bad = || {
            ToolError::invalid(format!(
                "Parameter '{name}' must be an array of at most {max} names or ids. Fix the \
                 argument and retry."
            ))
        };
        let items = match self.get(name) {
            None => return Ok(Vec::new()),
            Some(Value::Array(items)) => items,
            Some(_) => return Err(bad()),
        };
        let mut out: Vec<String> = Vec::new();
        for item in items {
            let Value::String(s) = item else {
                return Err(bad());
            };
            let s = s.trim();
            if s.is_empty() || s.chars().count() > max_chars {
                return Err(bad());
            }
            if !out.iter().any(|o| o == s) {
                out.push(s.to_string());
            }
        }
        if out.len() > max {
            return Err(bad());
        }
        Ok(out)
    }

    /// Optional boolean (`true` / `false`, or the strings "true" / "false").
    pub fn opt_bool(&self, name: &str) -> Result<Option<bool>, ToolError> {
        match self.get(name) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(Value::String(s)) if s == "true" || s == "false" => Ok(Some(s == "true")),
            Some(_) => Err(ToolError::invalid(format!(
                "Parameter '{name}' must be true or false. Fix the argument and retry."
            ))),
        }
    }
}

/// Palette keys of the tag colours, in palette order (`TAG_COLORS` of `src/api/types.ts`).
pub const COLOR_NAMES: [&str; 16] = [
    "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "sky", "blue",
    "indigo", "violet", "purple", "pink", "rose",
];

/// Tag colour: index `0..=15` (integer or digits) or a palette key (case-insensitive).
pub fn color(args: &Args<'_>, name: &str) -> Result<u8, ToolError> {
    let Some(value) = args.get(name) else {
        return Ok(0);
    };
    if let Value::String(s) = value
        && let Some(index) = COLOR_NAMES
            .iter()
            .position(|c| c.eq_ignore_ascii_case(s.trim()))
    {
        return u8::try_from(index).map_err(|_| ToolError::internal());
    }
    match integer_of(value) {
        Some(n) if (0..16).contains(&n) => u8::try_from(n).map_err(|_| ToolError::internal()),
        _ => Err(ToolError::invalid(format!(
            "Parameter '{name}' must be a colour index from 0 to 15 or one of: {}. Fix the \
             argument and retry.",
            COLOR_NAMES.join(", ")
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::policy::Code;
    use serde_json::json;

    fn args(v: Value) -> Map<String, Value> {
        v.as_object().cloned().expect("object")
    }

    #[test]
    fn integers_accept_numeric_strings_and_refuse_floats() {
        let m = args(
            json!({"a": 20, "b": "20", "c": " 7 ", "d": 2.5, "e": "2.5", "f": "-3", "g": true, "h": -1}),
        );
        let a = Args::new(&m);
        assert_eq!(a.clamped("a", 0, 1, 50), Ok(20));
        assert_eq!(a.clamped("b", 0, 1, 50), Ok(20));
        assert_eq!(a.clamped("c", 0, 1, 50), Ok(7));
        for bad in ["d", "e", "f", "g", "h"] {
            assert_eq!(
                a.clamped(bad, 0, 1, 50).map_err(|e| e.code),
                Err(Code::InvalidArgument),
                "{bad}"
            );
        }
        assert_eq!(a.clamped("missing", 20, 1, 50), Ok(20));
    }

    #[test]
    fn clamps_report_the_value_used() {
        let m = args(json!({"limit": 500, "zero": 0, "max_chars": 10}));
        let a = Args::new(&m);
        assert_eq!(a.clamped("limit", 20, 1, 50), Ok(50));
        assert_eq!(a.clamped("zero", 20, 1, 50), Ok(1));
        assert_eq!(a.clamped("max_chars", 20_000, 1000, 20_000), Ok(1000));
    }

    #[test]
    fn ranged_integers_are_refused_outside_the_range() {
        let m = args(json!({"offset": 10_001, "ok": "10000"}));
        let a = Args::new(&m);
        assert!(a.opt_int("offset", 0, 10_000).is_err());
        assert_eq!(a.opt_int("ok", 0, 10_000), Ok(Some(10_000)));
        assert_eq!(a.opt_int("absent", 0, 10_000), Ok(None));
    }

    #[test]
    fn ids_are_strict_bounded_and_deduplicated() {
        let m = args(
            json!({"one": 3, "big": "18446744073709551615", "neg": -1, "float": 1.0, "s": "x"}),
        );
        let a = Args::new(&m);
        assert_eq!(a.id("one"), Ok(3));
        assert_eq!(a.id("big"), Ok(u64::MAX));
        for bad in ["neg", "float", "s", "absent"] {
            assert!(a.id(bad).is_err(), "{bad}");
        }
        let m = args(
            json!({"ids": [1, "2", 1, 3], "empty": [], "many": (0..201).collect::<Vec<u64>>(), "dups": vec![5; 300]}),
        );
        let a = Args::new(&m);
        assert_eq!(a.ids("ids", 200), Ok(vec![1, 2, 3]));
        assert!(a.ids("empty", 200).is_err());
        assert!(a.ids("many", 200).is_err());
        assert_eq!(a.ids("dups", 200), Ok(vec![5]), "bound applies after dedup");
        assert!(a.ids("absent", 200).is_err());
    }

    #[test]
    fn strings_and_lists_are_bounded() {
        let m = args(
            json!({"q": "x".repeat(2001), "names": ["a", "A", "a", " b "], "too_many": vec!["x"; 21].iter().enumerate().map(|(i, _)| i.to_string()).collect::<Vec<_>>(), "num": 3}),
        );
        let a = Args::new(&m);
        assert!(a.opt_str("q", 2000).is_err());
        assert_eq!(a.opt_str("absent", 10), Ok(None));
        assert!(a.req_str("absent", 10).is_err());
        assert!(a.opt_str("num", 10).is_err());
        assert_eq!(
            a.str_list("names", 20, 60),
            Ok(vec!["a".to_string(), "A".to_string(), "b".to_string()])
        );
        assert!(a.str_list("too_many", 20, 60).is_err());
    }

    #[test]
    fn colours_accept_an_index_or_a_palette_key() {
        let m = args(json!({"i": 15, "s": "3", "name": "Rose", "bad": 16, "word": "mauve"}));
        let a = Args::new(&m);
        assert_eq!(color(&a, "i"), Ok(15));
        assert_eq!(color(&a, "s"), Ok(3));
        assert_eq!(color(&a, "name"), Ok(15));
        assert_eq!(color(&a, "absent"), Ok(0));
        assert!(color(&a, "bad").is_err());
        assert!(color(&a, "word").is_err());
        let m = args(json!({"flag": "true", "no": false, "bad": 1}));
        let a = Args::new(&m);
        assert_eq!(a.opt_bool("flag"), Ok(Some(true)));
        assert_eq!(a.opt_bool("no"), Ok(Some(false)));
        assert!(a.opt_bool("bad").is_err());
    }
}
