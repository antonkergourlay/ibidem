//! Tests of the query parser (table-driven + light fuzzing).

use super::*;

/// 2024-06-15T12:00:00Z, UTC+2 time zone.
const CTX: ParseContext = ParseContext {
    now: 1_718_452_800,
    zone: DateZone::Fixed(7200),
};

fn q(input: &str) -> Query {
    parse_with(input, &CTX)
}

/// English messages of the warnings, joined (readable assertions).
fn messages(warnings: &[Warning]) -> String {
    warnings
        .iter()
        .map(Warning::to_string)
        .collect::<Vec<_>>()
        .join(" | ")
}

/// `(code, params, message)` of the single warning of `input`.
fn single_warning(input: &str) -> (String, Params, String) {
    let w = q(input).warnings;
    assert_eq!(w.len(), 1, "{input:?}: {w:?}");
    let w = &w[0];
    (
        w.code.clone(),
        w.params
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        w.message.clone(),
    )
}

type Params = Vec<(String, String)>;

fn p(pairs: &[(&str, &str)]) -> Params {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// (input, expected AST in readable form, warning expected?)
const CASES: &[(&str, &str, bool)] = &[
    // --- empty / free text ---
    ("", "ALL", false),
    ("   \t ", "ALL", false),
    ("foo", "any:foo", false),
    ("Foo BAR", "(and any:foo any:bar)", false),
    ("Résumé", "any:résumé", false),
    ("CAFÉ", "any:café", false),
    ("\"Hello World\"", "any:\"Hello World\"", false),
    ("“résumé budget”", "any:\"résumé budget\"", false),
    ("« résumé »", "any:\"résumé\"", false),
    ("„Grüße“", "any:\"Grüße\"", false),
    ("\"\"", "ALL", false),
    ("rapp*", "any:rapp*", false),
    ("Rapp**", "any:rapp*", false),
    ("foo-bar", "any:foo-bar", false),
    ("re: meeting", "(and any:re: any:meeting)", false),
    (
        "http://example.com/a?b=c",
        "any:http://example.com/a?b=c",
        false,
    ),
    ("foo:bar", "any:foo:bar", true),
    ("12:30", "any:12:30", false),
    // --- text operators ---
    ("from:alice", "from:alice", false),
    ("FROM:Alice", "from:alice", false),
    ("from: alice", "from:alice", false),
    ("to:Bob@Example.com", "to:bob@example.com", false),
    ("cc:carol", "cc:carol", false),
    ("bcc:dave", "bcc:dave", false),
    ("subject:Budget", "subject:budget", false),
    ("subject:\"Q3 report\"", "subject:\"Q3 report\"", false),
    ("body:\"exact phrase\"", "body:\"exact phrase\"", false),
    ("body:rapp*", "body:rapp*", false),
    ("filename:pdf", "filename:pdf", false),
    ("filename:Report.PDF", "filename:report.pdf", false),
    ("attachment:Invoice", "attachment:invoice", false),
    (
        "ATTACHMENT:\"Q3 Report\"",
        "attachment:\"Q3 Report\"",
        false,
    ),
    ("attachment:rapp*", "attachment:rapp*", false),
    (
        "-attachment:draft",
        "(and ALL (not attachment:draft))",
        false,
    ),
    ("label:Work", "label:Work", false),
    ("label:\"Mes Projets\"", "label:\"Mes Projets\"", false),
    ("label:Travail/Clients", "label:Travail/Clients", false),
    ("from:-x", "from:-x", false),
    ("subject:OR", "subject:or", false),
    ("from:a:b", "from:a:b", false),
    // --- value groups ---
    ("from:(alice bob)", "(and from:alice from:bob)", false),
    ("from:(alice OR bob)", "(or from:alice from:bob)", false),
    ("from:{alice bob}", "(or from:alice from:bob)", false),
    ("subject:(a -b)", "(and subject:a (not subject:b))", false),
    ("subject:(a to:z)", "(and subject:a to:z)", false),
    (
        "is:(unread starred)",
        "(and (or label:Unread label:Non lus) (or label:Starred label:Suivis))",
        false,
    ),
    // --- has / is / in / thread ---
    ("has:attachment", "has:attachment", false),
    ("HAS:Attachment", "has:attachment", false),
    ("has:nouserlabels", "ALL", true),
    ("has:drive", "ALL", true),
    ("is:unread", "(or label:Unread label:Non lus)", false),
    (
        "is:read",
        "(and ALL (not (or label:Unread label:Non lus)))",
        false,
    ),
    ("is:starred", "(or label:Starred label:Suivis)", false),
    ("is:important", "label:Important", false),
    ("is:foo", "ALL", true),
    (
        "in:inbox",
        "(or label:Inbox label:Boîte de réception)",
        false,
    ),
    (
        "in:sent",
        "(or label:Sent label:Envoyés label:Messages envoyés)",
        false,
    ),
    (
        "in:drafts",
        "(or label:Drafts label:Draft label:Brouillons)",
        false,
    ),
    ("in:spam", "label:Spam", false),
    ("in:trash", "(or label:Trash label:Corbeille)", false),
    ("in:anywhere", "ALL", false),
    ("in:anywhere foo", "any:foo", false),
    ("in:Clients", "label:Clients", false),
    ("thread:AbC123", "thread:AbC123", false),
    // --- absolute dates (+02:00 time zone) ---
    ("after:2024/01/01", "date>=2023-12-31T22:00:00Z", false),
    ("after:2024-01-01", "date>=2023-12-31T22:00:00Z", false),
    ("before:15/03/2024", "date<2024-03-14T22:00:00Z", false),
    ("before:15-03-2024", "date<2024-03-14T22:00:00Z", false),
    ("before:2024/3/5", "date<2024-03-04T22:00:00Z", false),
    ("after:2024/05", "date>=2024-04-30T22:00:00Z", false),
    ("after:2024-05", "date>=2024-04-30T22:00:00Z", false),
    ("after:2024", "date>=2023-12-31T22:00:00Z", false),
    ("before:2024", "date<2023-12-31T22:00:00Z", false),
    ("before:\"2024/01/02\"", "date<2024-01-01T22:00:00Z", false),
    (
        "after:2024/01/01 before:2024/02/01",
        "(and date>=2023-12-31T22:00:00Z date<2024-01-31T22:00:00Z)",
        false,
    ),
    ("after:2024/02/30", "ALL", true),
    ("after:2024/13", "ALL", true),
    ("before:yesterday", "ALL", true),
    ("before:24", "ALL", true),
    // --- relative dates (now = 2024-06-15T12:00:00Z) ---
    ("older_than:3d", "date<2024-06-12T12:00:00Z", false),
    ("newer_than:2w", "date>=2024-06-01T12:00:00Z", false),
    ("older_than:6m", "date<2023-12-18T12:00:00Z", false),
    ("newer_than:1y", "date>=2023-06-16T12:00:00Z", false),
    ("newer_than:1Y", "date>=2023-06-16T12:00:00Z", false),
    ("older_than:3x", "ALL", true),
    ("older_than:d", "ALL", true),
    ("newer_than:99999999999999999999d", "ALL", true),
    // --- sizes ---
    ("larger:10M", "size>10485760", false),
    ("smaller:500K", "size<512000", false),
    ("larger:1G", "size>1073741824", false),
    ("larger:12345", "size>12345", false),
    ("larger:10MB", "size>10485760", false),
    ("smaller:2mo", "size<2097152", false),
    ("larger:5k", "size>5120", false),
    ("larger:abc", "ALL", true),
    ("larger:10T", "ALL", true),
    ("larger:99999999999999999999G", "ALL", true),
    // --- booleans, precedence ---
    ("a OR b", "(or any:a any:b)", false),
    ("a | b", "(or any:a any:b)", false),
    ("a|b", "(or any:a any:b)", false),
    ("a OR b OR c", "(or any:a any:b any:c)", false),
    ("a b OR c d", "(and any:a (or any:b any:c) any:d)", false),
    ("a or b", "(and any:a any:or any:b)", false),
    ("a AND b", "(and any:a any:b)", false),
    ("(a b) OR c", "(or (and any:a any:b) any:c)", false),
    ("a OR (b c)", "(or any:a (and any:b any:c))", false),
    (
        "(a OR b) (c OR d)",
        "(and (or any:a any:b) (or any:c any:d))",
        false,
    ),
    ("((a))", "any:a", false),
    ("(a b) c", "(and any:a any:b any:c)", false),
    ("{a b c}", "(or any:a any:b any:c)", false),
    ("{a OR b}", "(or any:a any:b)", false),
    ("{(a b) c}", "(or (and any:a any:b) any:c)", false),
    ("from:alice OR from:bob", "(or from:alice from:bob)", false),
    // --- negation ---
    ("-foo", "(and ALL (not any:foo))", false),
    ("foo -bar", "(and any:foo (not any:bar))", false),
    ("--foo", "any:foo", false),
    ("---foo", "(and ALL (not any:foo))", false),
    ("-(a b) c", "(and (not (and any:a any:b)) any:c)", false),
    ("-{a b}", "(and ALL (not (or any:a any:b)))", false),
    ("-from:x", "(and ALL (not from:x))", false),
    ("-\"a b\" c", "(and (not any:\"a b\") any:c)", false),
    ("a OR -b", "(or any:a (and ALL (not any:b)))", false),
    ("-is:read", "(or label:Unread label:Non lus)", false),
    ("-a -b", "(and ALL (not any:a) (not any:b))", false),
    (
        "-(-a -b)",
        "(and ALL (not (and ALL (not any:a) (not any:b))))",
        false,
    ),
    ("-", "ALL", false),
    ("a - b", "(and any:a any:b)", false),
    // --- realistic combinations ---
    (
        "from:alice subject:\"q3 report\" has:attachment after:2024",
        "(and from:alice subject:\"q3 report\" has:attachment date>=2023-12-31T22:00:00Z)",
        false,
    ),
    (
        "from:alice -is:read larger:1M",
        "(and from:alice (or label:Unread label:Non lus) size>1048576)",
        false,
    ),
    // --- tricky cases ---
    ("from:", "ALL", true),
    ("from: OR x", "any:x", true),
    (":", "ALL", true),
    ("\"unclosed phrase", "any:\"unclosed phrase\"", true),
    ("(a b", "(and any:a any:b)", true),
    ("a b)", "(and any:a any:b)", true),
    ("{a b", "(or any:a any:b)", true),
    ("a}", "any:a", true),
    ("()", "ALL", false),
    ("a () b", "(and any:a any:b)", false),
    ("OR a", "any:a", true),
    ("a OR", "any:a", true),
    ("OR", "ALL", true),
    ("a OR OR b", "(or any:a any:b)", false),
    ("🎉 café", "any:café", true),
    ("*", "ALL", true),
    ("”»", "ALL", false),
    // --- annotations (tags, virtual folders): value not folded ---
    ("tag:Urgent", "tag:Urgent", false),
    ("TAG:Urgent", "tag:Urgent", false),
    ("tag:\"Client Atlas\"", "tag:\"Client Atlas\"", false),
    ("-tag:x", "(and ALL (not tag:x))", false),
    ("foo -tag:x", "(and any:foo (not tag:x))", false),
    (
        "folder:\"Invoices 2026\" from:alice",
        "(and folder:\"Invoices 2026\" from:alice)",
        false,
    ),
    (
        "folder:x has:attachment",
        "(and folder:x has:attachment)",
        false,
    ),
    ("tag:a OR folder:b", "(or tag:a folder:b)", false),
    ("tag:(a b)", "(and tag:a tag:b)", false),
    ("tag:", "ALL", true),
    ("folder:\"\"", "ALL", true),
];

#[test]
fn table_driven_cases() {
    let mut failures = Vec::new();
    for (input, expected, expect_warning) in CASES {
        let query = q(input);
        let got = query.root.to_string();
        if got != *expected {
            failures.push(format!("{input:?}: expected {expected}, got {got}"));
        }
        if query.warnings.is_empty() == *expect_warning {
            failures.push(format!(
                "{input:?}: warning expected = {expect_warning}, got {:?}",
                query.warnings
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn has_enough_cases() {
    assert!(CASES.len() >= 60);
}

#[test]
fn ast_structure_and_terms() {
    assert_eq!(
        q("from:alice").root,
        Node::Text {
            field: TextField::From,
            term: Term::Word("alice".into())
        }
    );
    assert_eq!(
        q("filename:pdf").root,
        Node::Text {
            field: TextField::Filename,
            term: Term::Word("pdf".into())
        }
    );
    assert_eq!(
        q("rapp*").root,
        Node::Text {
            field: TextField::Any,
            term: Term::Prefix("rapp".into())
        }
    );
    assert_eq!(
        q("\" a b \"").root,
        Node::Text {
            field: TextField::Any,
            term: Term::Phrase("a b".into())
        }
    );
    assert_eq!(q("").root, Node::MatchAll);
    assert_eq!(q("has:attachment").root, Node::HasAttachment);
    assert_eq!(
        q("after:2024/01/01").root,
        Node::DateRange {
            from: Some(1_704_060_000),
            to: None
        }
    );
    assert_eq!(
        q("larger:10M").root,
        Node::SizeRange {
            larger_than: Some(10 * 1024 * 1024),
            smaller_than: None
        }
    );
    assert_eq!(q("thread:t-42").root, Node::Thread("t-42".into()));
    assert_eq!(
        q("-from:x").root,
        Node::And(vec![
            Node::MatchAll,
            Node::Not(Box::new(Node::Text {
                field: TextField::From,
                term: Term::Word("x".into())
            })),
        ])
    );
}

#[test]
fn timezone_is_applied_to_absolute_dates() {
    let utc = ParseContext {
        now: CTX.now,
        zone: DateZone::Fixed(0),
    };
    let west = ParseContext {
        now: CTX.now,
        zone: DateZone::Fixed(-5 * 3600),
    };
    assert_eq!(
        parse_with("after:2024/01/01", &utc).root,
        Node::DateRange {
            from: Some(1_704_067_200),
            to: None
        }
    );
    assert_eq!(
        parse_with("before:2024/01/01", &west).root,
        Node::DateRange {
            from: None,
            to: Some(1_704_067_200 + 5 * 3600)
        }
    );
}

#[test]
fn highlight_terms_are_positive_text_terms_in_order() {
    let cases: &[(&str, &[&str])] = &[
        ("", &[]),
        ("Foo bar", &["foo", "bar"]),
        ("foo foo FOO", &["foo"]),
        ("\"Hello World\" rapp*", &["Hello World", "rapp"]),
        (
            "from:alice subject:budget body:q3",
            &["alice", "budget", "q3"],
        ),
        ("foo -bar -(baz qux)", &["foo"]),
        ("--foo", &["foo"]),
        ("label:Work is:unread has:attachment after:2024", &[]),
        ("filename:pdf", &["pdf"]),
        ("attachment:zebra -attachment:lion", &["zebra"]),
        ("a OR b", &["a", "b"]),
        ("from:(alice bob)", &["alice", "bob"]),
        ("-(a -b)", &["b"]),
    ];
    for (input, expected) in cases {
        let got = q(input).highlight_terms;
        let expected: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
        assert_eq!(got, expected, "highlight_terms of {input:?}");
    }
}

#[test]
fn warnings_are_english_and_specific() {
    let w = q("before:yesterday").warnings;
    assert_eq!(
        w,
        vec![Warning::new(
            crate::messages::WarningCode::InvalidDate,
            [
                ("op", "before".to_string()),
                ("value", "yesterday".to_string())
            ]
        )]
    );
    assert_eq!(w[0].message, "Invalid date for before: \"yesterday\"");
    let w = messages(&q("foo:bar").warnings);
    assert!(w.contains("foo:"), "{w}");
    let w = messages(&q("from:").warnings);
    assert!(w.contains("from:"), "{w}");
    let w = messages(&q("larger:abc").warnings);
    assert!(w.contains("larger:") && w.contains("abc"), "{w}");
    let w = messages(&q("\"abc").warnings);
    assert!(w.to_lowercase().contains("quotation marks"), "{w}");
    let w = messages(&q("(abc").warnings);
    assert!(w.to_lowercase().contains("parenthesis"), "{w}");
    // Identical warnings are not repeated.
    assert_eq!(q("foo:a bar:b baz:c").warnings.len(), 3);
    assert_eq!(q("foo:a foo:b").warnings.len(), 1);
    assert_eq!(q("x:a x:a").warnings.len(), 1);
}

#[test]
fn every_warning_site_has_its_code_params_and_text() {
    let cases: Vec<(&str, &str, Params, &str)> = vec![
        ("(abc", "unclosed_paren", p(&[]), "Unclosed parenthesis"),
        ("is:{unread", "unclosed_brace", p(&[]), "Unclosed brace"),
        (
            "\"abc",
            "unclosed_quotes",
            p(&[]),
            "Unclosed quotation marks (phrase runs to the end of the query)",
        ),
        (
            "abc)",
            "stray_close_paren",
            p(&[]),
            "Closing parenthesis without an opening one (ignored)",
        ),
        (
            "abc}",
            "stray_close_brace",
            p(&[]),
            "Closing brace without an opening one (ignored)",
        ),
        (
            "OR abc",
            "or_missing_left",
            p(&[]),
            "OR without a left operand (ignored)",
        ),
        (
            "abc OR",
            "or_missing_right",
            p(&[]),
            "OR without a right operand (ignored)",
        ),
        (
            "after:2024/13/45",
            "invalid_date",
            p(&[("op", "after"), ("value", "2024/13/45")]),
            "Invalid date for after: \"2024/13/45\"",
        ),
        (
            "older_than:soon",
            "invalid_duration",
            p(&[("op", "older_than"), ("value", "soon")]),
            "Invalid duration for older_than: \"soon\"",
        ),
        (
            "smaller:big",
            "invalid_size",
            p(&[("op", "smaller"), ("value", "big")]),
            "Invalid size for smaller: \"big\"",
        ),
        (
            "foo:bar",
            "unknown_operator",
            p(&[("op", "foo")]),
            "Unknown operator \"foo:\" (searched as text)",
        ),
        (
            "from:",
            "missing_value",
            p(&[("op", "from")]),
            "Missing value for from: (ignored)",
        ),
        (
            "thread:\"\"",
            "missing_value",
            p(&[("op", "thread")]),
            "Missing value for thread: (ignored)",
        ),
        (
            "is:muted",
            "unsupported_value",
            p(&[("op", "is"), ("value", "muted")]),
            "Unsupported value for is: \"muted\" (ignored)",
        ),
        (
            "has:nouserlabels",
            "unsupported_value",
            p(&[("op", "has"), ("value", "nouserlabels")]),
            "Unsupported value for has: \"nouserlabels\" (ignored)",
        ),
        (
            "subject:!!!",
            "term_ignored",
            p(&[("term", "!!!")]),
            "Term ignored (no letter or digit): \"!!!\"",
        ),
    ];
    for (input, code, params, message) in cases {
        assert_eq!(
            single_warning(input),
            (code.to_string(), params, message.to_string()),
            "{input:?}"
        );
    }
    let deep = format!("{}a{}", "(".repeat(40), ")".repeat(40));
    let w = q(&deep).warnings;
    assert!(
        w.iter().any(|w| w.code == "nesting_too_deep"
            && w.params.get("max").map(String::as_str) == Some("32")
            && w.message == "Nesting too deep: groups flattened beyond 32 levels"),
        "{w:?}"
    );
}

#[test]
fn warnings_are_deduplicated_by_code_and_params() {
    // Same code, other params: two warnings.
    let w = q("before:x before:y").warnings;
    assert_eq!(w.len(), 2, "{w:?}");
    // Same code and params: one warning.
    assert_eq!(q("before:x after:y before:x").warnings.len(), 2);
    // Other codes are kept next to it.
    let w = q("has:nouserlabels has:nouserlabels subject:!!!").warnings;
    assert_eq!(w.len(), 2, "{w:?}");
    assert_eq!(w[0].code, "unsupported_value");
    assert_eq!(w[1].code, "term_ignored");
}

#[test]
fn warning_serialises_code_params_and_message() {
    let w = q("larger:abc").warnings;
    assert_eq!(
        serde_json::to_value(&w).expect("json"),
        serde_json::json!([{
            "code": "invalid_size",
            "params": { "op": "larger", "value": "abc" },
            "message": "Invalid size for larger: \"abc\""
        }])
    );
}

#[test]
fn deep_nesting_and_long_inputs_do_not_overflow() {
    let deep = format!("{}a{}", "(".repeat(100_000), ")".repeat(100_000));
    let query = q(&deep);
    assert_eq!(query.root.to_string(), "any:a");
    assert!(!query.warnings.is_empty());

    let deep_field = "from:(".repeat(50_000);
    let _ = q(&deep_field);

    let negs = format!("{}a", "-".repeat(100_001));
    assert_eq!(q(&negs).root.to_string(), "(and ALL (not any:a))");

    let long = "mot ".repeat(50_000);
    let query = q(&long);
    assert_eq!(query.highlight_terms, vec!["mot".to_string()]);
    assert!(query.warnings.len() <= MAX_WARNINGS);

    let long_word = "x".repeat(1_000_000);
    assert_eq!(
        q(&long_word).root,
        Node::Text {
            field: TextField::Any,
            term: Term::Word(long_word)
        }
    );

    let many_warnings: String = (0..1000).map(|i| format!("zz:v{i} ")).collect();
    assert!(q(&many_warnings).warnings.len() <= MAX_WARNINGS);
}

/// Deterministic pseudo-random generator (xorshift64*), without dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        let len = items.len() as u64;
        items[(self.next() % len) as usize]
    }
}

const FUZZ_TOKENS: &[&str] = &[
    "a",
    "Foo",
    "résumé",
    "🎉",
    "OR",
    "or",
    "AND",
    "|",
    "-",
    "--",
    "(",
    ")",
    "{",
    "}",
    "\"",
    "“",
    "”",
    "«",
    "»",
    "„",
    ":",
    "*",
    "x*",
    "from:",
    "to:",
    "cc:",
    "bcc:",
    "subject:",
    "body:",
    "filename:",
    "attachment:",
    "label:",
    "has:",
    "is:",
    "in:",
    "thread:",
    "tag:",
    "folder:",
    "before:",
    "after:",
    "older_than:",
    "newer_than:",
    "larger:",
    "smaller:",
    "attachment",
    "unread",
    "read",
    "drafts",
    "anywhere",
    "nouserlabels",
    "2024",
    "2024/01/01",
    "31/12/2023",
    "2024-13-45",
    "3d",
    "6m",
    "1y",
    "10M",
    "500K",
    "1G",
    "99999999999999999999",
    "foo:bar",
    "http://x",
    " ",
    "  ",
    "\t",
    "\u{a0}",
    "é",
    "\u{301}",
    "\0",
    "\\",
    "'",
    ",",
    ".",
];

fn assert_invariants(node: &Node, top: bool) {
    match node {
        Node::And(children) | Node::Or(children) => {
            assert!(children.len() >= 2, "{node}");
            for c in children {
                if let (Node::And(_), Node::And(_)) | (Node::Or(_), Node::Or(_)) = (node, c) {
                    panic!("not flattened: {node}");
                }
                if matches!(node, Node::Or(_)) {
                    assert!(!matches!(c, Node::Not(_)), "bare Not in Or: {node}");
                }
                assert_invariants(c, false);
            }
            if let Node::And(children) = node {
                assert!(
                    children.iter().any(|c| !matches!(c, Node::Not(_))),
                    "And without a positive clause: {node}"
                );
            }
        }
        Node::Not(inner) => {
            assert!(!top, "bare Not at the root: {node}");
            assert!(!matches!(**inner, Node::Not(_)), "double negation: {node}");
            assert_invariants(inner, false);
        }
        Node::Text { term, .. } => {
            let (Term::Word(s) | Term::Phrase(s) | Term::Prefix(s)) = term;
            assert!(s.chars().any(char::is_alphanumeric), "empty term: {node}");
            if let Term::Prefix(p) = term {
                assert!(!p.ends_with('*'), "prefix with *: {node}");
            }
        }
        _ => {}
    }
}

#[test]
fn fuzz_never_panics_and_keeps_invariants() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..10_000 {
        let n = (rng.next() % 12) as usize;
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(rng.pick(FUZZ_TOKENS));
            if rng.next().is_multiple_of(2) {
                s.push(' ');
            }
        }
        let first = q(&s);
        assert_invariants(&first.root, true);
        assert!(first.warnings.len() <= MAX_WARNINGS);
        for t in &first.highlight_terms {
            assert!(!t.is_empty(), "{s:?} → {t:?}");
        }
        // Determinism: two identical parses give the same result.
        assert_eq!(first, q(&s), "{s:?}");
        // The readable form can always be computed.
        let _ = first.root.to_string();
    }
}

#[test]
fn tag_and_folder_nodes_keep_raw_value_and_are_not_highlighted() {
    assert_eq!(q("tag:Urgent").root, Node::Tag("Urgent".into()));
    assert_eq!(
        q("folder:\"  Factures 2026 \"").root,
        Node::Folder("Factures 2026".into())
    );
    assert_eq!(
        q("-folder:Archive").root,
        Node::And(vec![
            Node::MatchAll,
            Node::Not(Box::new(Node::Folder("Archive".into())))
        ])
    );
    let query = q("tag:\"Client Atlas\" budget folder:Invoices");
    assert_eq!(query.highlight_terms, vec!["budget".to_string()]);
    assert!(query.warnings.is_empty());
    let empty = q("tag:\"\"");
    assert_eq!(
        messages(&empty.warnings),
        "Missing value for tag: (ignored)".to_string()
    );
    assert_eq!(empty.warnings[0].code, "missing_value");
}

#[test]
fn id_set_display_is_readable() {
    assert_eq!(Node::IdSet(vec![3, 1, 2]).to_string(), "ids[3,1,2]");
    assert_eq!(Node::IdSet(Vec::new()).to_string(), "ids[]");
    assert_eq!(Node::Tag("a\"b".into()).to_string(), "tag:\"a\\\"b\"");
}

#[test]
fn local_context_parse_does_not_panic() {
    let query = parse("from:alice newer_than:2d");
    assert!(query.warnings.is_empty());
}

#[test]
fn renaming_annotation_terms_rewrites_only_matching_operator_values() {
    use AnnotationOperator::{Folder, Tag};
    let rename = |q: &str, op, old: &str, new: &str| rename_annotation_term(q, op, old, new);
    // Word, phrase, negation, case, parentheses: only the value changes.
    assert_eq!(
        rename("-tag:Processed from:x", Tag, "processed", "Done").as_deref(),
        Some("-tag:\"Done\" from:x")
    );
    assert_eq!(
        rename(
            "(TAG:\"processed \" OR folder:Processed) subject:\"tag:Processed\"",
            Tag,
            "Processed",
            "To review"
        )
        .as_deref(),
        Some("(TAG:\"To review\" OR folder:Processed) subject:\"tag:Processed\"")
    );
    assert_eq!(
        rename(
            "(tag:Processed)|tag:«Processed» tag:“Processed”",
            Tag,
            "Processed",
            "Done"
        )
        .as_deref(),
        Some("(tag:\"Done\")|tag:\"Done\" tag:\"Done\"")
    );
    // Unclosed quotes: the phrase runs to the end (like the lexer).
    assert_eq!(
        rename("from:a tag:\"Processed", Tag, "Processed", "Done").as_deref(),
        Some("from:a tag:\"Done\"")
    );
    assert_eq!(
        rename("folder:Docs tag:Docs", Folder, "docs", "Documents 2026").as_deref(),
        Some("folder:\"Documents 2026\" tag:Docs")
    );
    // Nothing to rewrite: other name, value of another operator, word containing `tag:`, empty value.
    for untouched in [
        "tag:Processing",
        "from:tag:Processed",
        "foo:tag:Processed",
        "\"tag:Processed\"",
        "tag: Processed",
        "tag:",
        "",
    ] {
        assert_eq!(
            rename(untouched, Tag, "Processed", "Done"),
            None,
            "{untouched}"
        );
    }
    // The rewritten query does designate the new name.
    let rewritten = rename("-tag:Processed", Tag, "Processed", "Done").expect("rewritten");
    assert_eq!(q(&rewritten).root.to_string(), "(and ALL (not tag:Done))");
    assert_eq!(
        rename("--tag:Processed", Tag, "Processed", "Done").as_deref(),
        Some("--tag:\"Done\"")
    );
}
