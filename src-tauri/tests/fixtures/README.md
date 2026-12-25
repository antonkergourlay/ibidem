# mbox fixtures

Test files used by `src/mbox/` (and reusable by the other modules and the integration
tests). All of them are generated deterministically by `generate.py`:

```sh
python3 -I src-tauri/tests/fixtures/generate.py
```

Do not edit them by hand: change the generator, then regenerate (the tests
`mbox::splitter::tests::fixture_message_counts` and `mbox::message::tests::*` check their content).

The content is in English, except where the language is what a fixture tests: RFC 2047
encoded words, legacy and CJK charsets, and the labels of a French Gmail export
(`gmail-labels.mbox`).

Archive and Maildir fixtures (v0.8: split Takeout zips, a zip without a mailbox, a truncated
zip, `.mbox.gz` files, a Maildir with subfolders) live in `archives/`, built by their own
generator (its docstring lists every file):

```sh
python3 -I src-tauri/tests/fixtures/archives/generate.py
```

## Edge cases (one file per case)

| File | Msgs | What is covered |
|---|---:|---|
| `empty-file.mbox` | 0 | empty file (0 bytes) |
| `mboxrd-escaped-from.mbox` | 2 | `>From`, `>>From`, `>>>From` at the start of a line (one level removed when parsing), `>From` in the middle of a line left intact |
| `from-in-body.mbox` | 2 | `From …` lines in a body without a blank line before them (including a full envelope), and `From here on…` after a blank line but not an envelope → no split |
| `crlf.mbox` | 3 | CRLF line endings everywhere, `>From` escaped in CRLF |
| `multipart-nested.mbox` | 1 | `multipart/mixed` ⊃ `multipart/alternative` ⊃ (QP `text/plain` with UTF-8 `résumé` + `multipart/related` ⊃ (`text/html` + `image/png` with a `Content-ID` referenced by `cid:`)) + PDF attachment |
| `rfc2047-subjects.mbox` | 3 | UTF-8 base64 and ISO-8859-1 QP subjects, adjacent encoded words; encoded sender/recipient names; uppercase address (→ lowercase). French content on purpose |
| `legacy-charsets.mbox` | 2 | 8-bit `ISO-8859-1` then `windows-1252` bodies (`€`, `’`, `œ`). French bodies on purpose |
| `cjk-charsets.mbox` | 5 | RFC 2047 B subjects and names + bodies in `ISO-2022-JP` (7 bits), `GB2312`, `Shift_JIS`, `EUC-KR`, `Big5` (8 bits) |
| `attachments.mbox` | 2 | (1) RFC 2231 names (`filename*=UTF-8''…` and `filename*0*`/`filename*1*` continuation), `text/plain` attachment; (2) HTML only (text derived from the HTML), inline image with a `Content-ID` and no disposition, PDF `Content-Disposition: inline` with a `Content-ID` **not referenced** by `cid:` (hence a real attachment) |
| `dates.mbox` | 3 | missing `Date` → envelope date; invalid `Date` → envelope date (`date_raw` kept); valid `Date` with a `+0100` zone takes precedence |
| `duplicate-message-id.mbox` | 2 | two messages with the same `Message-ID` |
| `gmail-labels.mbox` | 2 | labels of a French Gmail export: `X-Gmail-Labels: Inbox,Important,Catégorie: Réseaux sociaux`, `X-GM-THRID`; duplicates, spaces, empty label, quoted label containing a comma (`"Projets, perso"`) |
| `empty-message.mbox` | 3 | message reduced to its envelope; message with headers and no body; normal message |
| `non-utf8.mbox` | 1 | bytes that are invalid in UTF-8 in `From:`/`Subject:` and in the body (including `\0`) |
| `long-line.mbox` | 2 | body line of 1,052,672 bytes (> 1 MB), then a normal message |
| `leading-garbage.mbox` | 2 | stray text before the first envelope (ignored) |
| `bom.mbox` | 1 | UTF-8 BOM before the first envelope (ignored) |
| `no-final-newline.mbox` | 2 | last message without a final line break |
| `thunderbird-expunged.mbox` | 5 | Thunderbird folder that was not compacted: `X-Mozilla-Status` with the `0x0008` bit (messages 1 and 3, one with a lowercase header ending with `\r`) → not indexed, ids 0, 2, 4 kept; `X-Mozilla-Status2` ignored; non-hexadecimal value → kept |
| `envelope-variants.mbox` | 4 | Gmail Takeout (`+0000` before the year), Thunderbird (`From - …`), `MAILER-DAEMON`, classic (`Sat Jan  3 01:05:34 1996`) envelopes; no `Date` header → envelope date |

## Message files (`eml/`, import of v0.5)

Used by `src/import/` and `src/state/import_tests.rs`, which build folder trees from them in a
temporary directory (nested folders, hidden files, symbolic links, non-mail files).

| File | What is covered |
|---|---|
| `eml/simple.eml` | LF message; body lines starting with `From `, `>From ` and a full envelope line after a blank line (mboxrd escaping, no split) |
| `eml/crlf-bom.eml` | UTF-8 BOM and CRLF line endings; `Return-Path` used as the envelope sender |
| `eml/apple.emlx` | Apple Mail format: byte count line (padded with spaces), the message, then an XML property list that must not be imported |
| `eml/not-mail.eml` | plain notes with a `.eml` extension: refused (`unsupported_file`) or skipped and counted as an error inside a folder |

## `gmail-takeout-sample.mbox`: realistic sample (30 messages)

Gmail Takeout format: `From <id>@xxx Mon Jan 08 09:15:00 +0000 2024` envelopes, `X-GM-THRID`
and `X-Gmail-Labels` headers, `Delivered-To: sam.owner@example.net`. Every message has a
`Message-ID`, a `Date` (`+0100` zone), `From`, `To`, `Subject` (non-ASCII encoded as RFC 2047
base64) and a non-empty body. Dates from 2024-01-08 to 2024-09-15, in file order.
Mailbox owner: **Sam Owner `<sam.owner@example.net>`**.

### Threads (`X-GM-THRID`, chained `In-Reply-To`/`References`)

| # (0-based) | Subject | Messages | Participants | Labels | Attachments |
|---|---|---:|---|---|---|
| 0–3 | Atlas project kickoff meeting | 4 | Alice Martin, Sam Owner, Bob Dupont (in Cc) | Inbox, Important, Projects/Atlas, Sent | `budget-atlas-2024.pdf` (msg 2) |
| 4–6 | Quarterly report Q3 | 3 | David Smith, Sam Owner | Inbox, Work, Sent | `report-q3.pdf` (msg 4) |
| 7–8 | Holiday photos | 2 | Claire Lefèvre, Sam Owner | Inbox, Family, Sent | `beach-photo.jpg`, `sunset.png` (msg 7) |
| 9–11 | Dinner on Saturday? | 3 | Emma García, Sam Owner | Inbox, Sent | none |
| 17–20 | [atlas] Fix crash on empty mbox (#42) | 4 | GitHub | Inbox, GitHub | none |

### Standalone messages

| # | Subject | Sender | Labels | Notes |
|---|---|---|---|---|
| 12–16 | 5 newsletters ("Top 10 tech trends of 2024", "Cybersecurity: good habits", "Special report: the sovereign cloud", "Rust 1.80 is out", "Your weekly digest") | Tech Weekly `<newsletter@techweekly.example>` | Category Promotions, Newsletters | HTML only (with `<style>`), text derived from the HTML |
| 21–23 | 3 notifications ("Emma García liked your photo", …) | Social Network `<notification@social.example>` | Category Social | `multipart/alternative` |
| 24 | Order #1234 confirmed | Online Shop `<orders@shop.example>` | Inbox, Purchases | `invoice-1234.pdf` |
| 25 | Your parcel is on its way | Online Shop | Purchases | |
| 26 | Your opinion matters | Online Shop | Purchases, Category Promotions | HTML only |
| 27 | You have WON 1,000,000 $$$ | Winner Dept `<prize@lottery.example>` | Spam | |
| 28 | Lunch tomorrow? | Sam Owner → David Smith | Drafts | |
| 29 | Archive: lease agreement | Bob Dupont | Archived, Important | `lease-agreement.pdf` |

### Totals (checked by `mbox::message::tests::takeout_sample_*`)

- 30 messages, 19 distinct `X-GM-THRID` values; 10 messages have an `html_body`.
- 5 messages with attachments, 6 attachments in total (4 PDF, 1 JPEG, 1 PNG), none inline.
- Senders: Sam Owner 5, Tech Weekly 5, GitHub 4, Social Network 3, Online Shop 3,
  Alice Martin 2, Bob Dupont 2, David Smith 2, Emma García 2, Claire Lefèvre 1, Winner Dept 1.
- Labels (number of messages): Inbox 13, Category Promotions 6, Newsletters 5, Projects/Atlas 4,
  Sent 4, GitHub 4, Important 3, Work 3, Category Social 3, Purchases 3, Family 2,
  Spam 1, Drafts 1, Archived 1.
- Message 2 contains an mboxrd-escaped body line (`>From my side the budget is ready.`).
- Useful words for search tests: "kickoff" (Atlas thread), "Paella", "Biarritz", "Revenue",
  "FR123456789" (tracking number), "headphones"; "garcia" and "lefevre" match the accented
  names accent-insensitively.
