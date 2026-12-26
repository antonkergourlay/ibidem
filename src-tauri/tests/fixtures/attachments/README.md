# Attachment text fixtures

Small files used by `src/mbox/extract/` and the index tests. They are generated
deterministically by `generate.py` (standard library only):

```sh
python3 -I src-tauri/tests/fixtures/attachments/generate.py
```

Do not edit them by hand: change the generator, then regenerate. Each file holds one
distinctive animal word, so a test can tell which format was extracted and indexed.

| File | Word | What is covered |
|---|---|---|
| `sample.pdf` | zebra, kangaroo | two pages, Helvetica Type1 font, exact cross-reference offsets |
| `ligatures.pdf` | efficient, office, workflow | macOS Quartz style ligatures: each `ﬁ` / `ﬂ` glyph is a text object of its own inside an `/ActualText` span, font widths given |
| `sample.doc` | (invented site visit) | Word 97, made by LibreOffice and not by the generator: a link field, a table, accents |
| `sample.docx` | platypus, quokka | paragraphs, `w:tab`, an `&amp;` entity, a header part, an `instrText` field code that must be skipped |
| `sample.xlsx` | wombat | shared strings (one with rich text runs), an inline string, a number |
| `sample.pptx` | koala, wallaby, dingo | slides stored out of order (`slide10`, `slide2`, `slide1`): read in numeric order |
| `sample.odt` | narwhal | heading, `text:s` and `text:tab`, automatic styles that must be skipped |
| `sample.ods` | lemur | table cells (tab separated) |
| `sample.odp` | ocelot | text box of a drawing page |
| `sample.csv` | capybara | CRLF line endings |
| `sample.html` | tapir | `head`, `title` and `style` skipped, entity decoded |
| `sample.md` | pangolin | Markdown kept as text |
| `sample.txt` | armadillo | windows-1252 bytes (not UTF-8) |
| `sample.rtf` | axolotl | font and color tables, an ignorable `\*` destination, `\'e9` and `荤?` |
| `sample.eml` | iguana | a complete message (headers and body) |
