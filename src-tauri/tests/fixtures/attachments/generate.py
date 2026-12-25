#!/usr/bin/env python3
"""Generates the attachment text fixtures (deterministic, standard library only).

Usage (from the repository root):  python3 -I src-tauri/tests/fixtures/attachments/generate.py

Every file holds one distinctive animal word so that a test can check that the text of that
format was extracted and indexed. The zip based formats use a fixed timestamp so that the
output is identical byte for byte on every run. See README.md for the content of each file.
"""

import os
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
FIXED_TIME = (2024, 1, 1, 0, 0, 0)


def write(name: str, data: bytes) -> None:
    with open(os.path.join(HERE, name), "wb") as f:
        f.write(data)


def write_zip(name: str, entries: list) -> None:
    """`entries`: list of (path, text, stored). Text is UTF-8 encoded."""
    path = os.path.join(HERE, name)
    with zipfile.ZipFile(path, "w") as z:
        for entry_name, text, stored in entries:
            info = zipfile.ZipInfo(entry_name, date_time=FIXED_TIME)
            info.compress_type = zipfile.ZIP_STORED if stored else zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            z.writestr(info, text.encode("utf-8"))


def pdf(pages: list, font: str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        raw: bool = False) -> bytes:
    """Minimal PDF 1.4: one font (Helvetica by default), one content stream per page (`raw`:
    the page strings are whole content streams), exact xref offsets."""
    objects = []
    page_count = len(pages)
    kids = " ".join(f"{3 + 2 * i} 0 R" for i in range(page_count))
    font_id = 3 + 2 * page_count
    objects.append(b"<< /Type /Catalog /Pages 2 0 R >>")
    objects.append(f"<< /Type /Pages /Kids [{kids}] /Count {page_count} >>".encode())
    for i, text in enumerate(pages):
        content_id = 4 + 2 * i
        objects.append(
            (
                f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
                f"/Resources << /Font << /F1 {font_id} 0 R >> >> /Contents {content_id} 0 R >>"
            ).encode()
        )
        stream = (text if raw else f"BT /F1 12 Tf 72 712 Td ({text}) Tj ET").encode("latin-1")
        objects.append(
            b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream"
        )
    objects.append(font.encode())
    out = bytearray(b"%PDF-1.4\n")
    offsets = []
    for number, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n".encode()
    out += b"0000000000 65535 f \n"
    for offset in offsets:
        out += f"{offset:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return bytes(out)


def ligatures_content() -> str:
    """Content stream in the macOS Quartz style: every ligature glyph (code 0xDE) is a text
    object of its own, at the exact end of the previous run, inside a span whose /ActualText
    gives its letters. Every glyph of the font is 500 units wide: 6 pt at 12 pt."""
    pieces = ["An ef", ("fi",), "cient of", ("fi",), "ce work", ("fl",), "ow."]
    x = 50.0
    out = []
    for piece in pieces:
        if isinstance(piece, tuple):
            out.append(
                f"/Span << /ActualText ({piece[0]}) >> BDC "
                f"BT 12 0 0 12 {x:g} 735 Tm /F1 1 Tf (\\336) Tj ET EMC"
            )
            x += 6
        else:
            out.append(f"BT 12 0 0 12 {x:g} 735 Tm /F1 1 Tf [ ({piece}) ] TJ ET")
            x += 6 * len(piece)
    return " ".join(out)


LIGATURE_FONT = (
    "<< /Type /Font /Subtype /TrueType /BaseFont /Ligatures /Encoding /WinAnsiEncoding "
    "/FirstChar 32 /LastChar 255 /Widths [" + " ".join(["500"] * 224) + "] >>"
)


CONTENT_TYPES = (
    '<?xml version="1.0" encoding="UTF-8"?>'
    '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
    '<Default Extension="xml" ContentType="application/xml"/></Types>'
)

DOCX_DOCUMENT = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>'
    "<w:p><w:r><w:t>Docx paragraph about the platypus</w:t></w:r></w:p>"
    '<w:p><w:r><w:t xml:space="preserve">Second </w:t></w:r><w:r><w:t>line</w:t><w:tab/>'
    "<w:t>after a tab &amp; an entity</w:t></w:r></w:p>"
    "<w:p><w:r><w:instrText>HYPERLINK ignored</w:instrText></w:r></w:p>"
    "</w:body></w:document>"
)

DOCX_HEADER = (
    '<?xml version="1.0" encoding="UTF-8"?>'
    '<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
    "<w:p><w:r><w:t>Header mentions the quokka</w:t></w:r></w:p></w:hdr>"
)

XLSX_WORKBOOK = (
    '<?xml version="1.0" encoding="UTF-8"?>'
    '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
    '<sheets><sheet name="Sheet1" sheetId="1"/></sheets></workbook>'
)

XLSX_SHARED = (
    '<?xml version="1.0" encoding="UTF-8"?>'
    '<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="2" uniqueCount="2">'
    "<si><t>Product</t></si><si><r><t>Wom</t></r><r><t>bat</t></r></si></sst>"
)

XLSX_SHEET = (
    '<?xml version="1.0" encoding="UTF-8"?>'
    '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
    '<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t>Price</t></is></c></row>'
    '<row r="2"><c r="A2" t="s"><v>1</v></c><c r="B2"><v>42.5</v></c></row>'
    "</sheetData></worksheet>"
)


def pptx_slide(text: str) -> str:
    return (
        '<?xml version="1.0" encoding="UTF-8"?>'
        '<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
        'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree>'
        f"<p:sp><p:txBody><a:p><a:r><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"
        "</p:spTree></p:cSld></p:sld>"
    )


ODF_NS = (
    'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" '
    'xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" '
    'xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" '
    'xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"'
)


def odf_content(body: str) -> str:
    return (
        '<?xml version="1.0" encoding="UTF-8"?>'
        f"<office:document-content {ODF_NS}>"
        "<office:automatic-styles><style>not text</style></office:automatic-styles>"
        f"<office:body>{body}</office:body></office:document-content>"
    )


def main() -> None:
    write(
        "sample.pdf",
        pdf(["Quarterly invoice for the zebra project", "Second page mentions the kangaroo"]),
    )
    write("ligatures.pdf", pdf([ligatures_content()], font=LIGATURE_FONT, raw=True))
    write_zip(
        "sample.docx",
        [
            ("[Content_Types].xml", CONTENT_TYPES, False),
            ("word/document.xml", DOCX_DOCUMENT, False),
            ("word/header1.xml", DOCX_HEADER, False),
        ],
    )
    write_zip(
        "sample.xlsx",
        [
            ("[Content_Types].xml", CONTENT_TYPES, False),
            ("xl/workbook.xml", XLSX_WORKBOOK, False),
            ("xl/sharedStrings.xml", XLSX_SHARED, False),
            ("xl/worksheets/sheet1.xml", XLSX_SHEET, False),
        ],
    )
    write_zip(
        "sample.pptx",
        [
            ("[Content_Types].xml", CONTENT_TYPES, False),
            ("ppt/presentation.xml", "<p:presentation/>", False),
            ("ppt/slides/slide10.xml", pptx_slide("Tenth slide about the dingo"), False),
            ("ppt/slides/slide2.xml", pptx_slide("Second slide about the wallaby"), False),
            ("ppt/slides/slide1.xml", pptx_slide("First slide about the koala"), False),
        ],
    )
    write_zip(
        "sample.odt",
        [
            ("mimetype", "application/vnd.oasis.opendocument.text", True),
            (
                "content.xml",
                odf_content(
                    "<office:text><text:h>Odt title</text:h>"
                    "<text:p>Odt text about the<text:s/>narwhal<text:tab/>end</text:p>"
                    "</office:text>"
                ),
                False,
            ),
        ],
    )
    write_zip(
        "sample.ods",
        [
            ("mimetype", "application/vnd.oasis.opendocument.spreadsheet", True),
            (
                "content.xml",
                odf_content(
                    "<office:spreadsheet><table:table><table:table-row>"
                    "<table:table-cell><text:p>Ods cell lemur</text:p></table:table-cell>"
                    "<table:table-cell><text:p>17</text:p></table:table-cell>"
                    "</table:table-row></table:table></office:spreadsheet>"
                ),
                False,
            ),
        ],
    )
    write_zip(
        "sample.odp",
        [
            ("mimetype", "application/vnd.oasis.opendocument.presentation", True),
            (
                "content.xml",
                odf_content(
                    "<office:presentation><draw:page><draw:frame><draw:text-box>"
                    "<text:p>Odp slide about the ocelot</text:p>"
                    "</draw:text-box></draw:frame></draw:page></office:presentation>"
                ),
                False,
            ),
        ],
    )
    write("sample.csv", b"name,animal\r\nAlice,capybara\r\n")
    write(
        "sample.html",
        b"<html><head><title>T</title><style>.x { color: red }</style></head>"
        b"<body><p>Html tapir &amp; friends</p></body></html>",
    )
    write("sample.md", b"# Notes\n\nMarkdown about the **pangolin**.\n")
    # windows-1252 bytes (not UTF-8): "Caf\xe9 armadillo".
    write("sample.txt", b"Caf\xe9 armadillo\n")
    write(
        "sample.rtf",
        b"{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Arial;}}{\\colortbl;\\red0\\green0\\blue0;}"
        b"{\\*\\generator Hidden generator;}\\f0 Rtf text about the \\b axolotl\\b0  caf\\'e9"
        b"\\par Second line \\u8364? euro}",
    )
    write(
        "sample.eml",
        b"From: Bob <bob@example.com>\r\nTo: alice@example.com\r\nSubject: Attached iguana\r\n"
        b"Date: Mon, 1 Jan 2024 10:00:00 +0000\r\nMessage-ID: <eml-1@example.com>\r\n"
        b"Content-Type: text/plain; charset=utf-8\r\n\r\nThe attached message body.\r\n",
    )


if __name__ == "__main__":
    main()
