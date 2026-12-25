#!/usr/bin/env python3
"""Builds the archive and Maildir fixtures of v0.8 (zip, gzip, Maildir).

Run from anywhere: `python3 -I src-tauri/tests/fixtures/archives/generate.py`. The output is
deterministic (fixed zip timestamps, gzip mtime 0), so running it again leaves git clean.

Files:
- takeout-20261201T000000Z-001.zip / -002.zip: a Google Takeout export split in two archives.
  The first holds `Takeout/Mail/All mail Including Spam and Trash-001.mbox` (2 messages) and
  `Takeout/Mail/Work.mbox` (1 message, written with zip64 headers); the second holds
  `Takeout/Mail/All mail Including Spam and Trash-002.mbox` (1 message) and non-mail files.
- takeout-two-mailboxes.zip: `Takeout/Mail/Inbox.mbox` (2 messages), `Takeout/Mail/Work.mbox`
  (1 message), a settings file and `archive_browser.html`.
- gzip-entry.zip: one `Mail/Archive.mbox.gz` entry (2 messages) and a `__MACOSX/` resource fork.
- no-mailbox.zip: a text file and an image, no mbox.
- truncated.zip: the first half of takeout-two-mailboxes.zip (no central directory).
- inbox.mbox.gz: 2 messages in two gzip members (multi-member file).
- understated.mbox.gz: one message of about 40 MB whose gzip trailer claims 1 KiB (a size that
  understates the content, for the disk space check made while writing).
- maildir/: a Maildir with an inbox, Maildir++ subfolders (.Sent, .Archive.2020, a folder name in
  IMAP modified UTF-7), a Dovecot FS layout subfolder (Projects/Alpha), a tmp/ message (ignored)
  and a loose .eml file at the root (ignored). File names avoid ':' so that the fixture checks out
  on Windows.
"""

import gzip
import io
import os
import shutil
import struct
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
DATE = (2026, 12, 1, 10, 0, 0)


def message(n, subject, sender="alice@example.com", labels=None):
    lines = [
        f"From {sender} Tue Dec 01 10:0{n % 10}:00 +0000 2026",
        f"From: Alice <{sender}>",
        "To: bob@example.com",
        f"Subject: {subject}",
        f"Date: Tue, 01 Dec 2026 10:0{n % 10}:00 +0000",
        f"Message-ID: <archive-{n}@example.com>",
    ]
    if labels:
        lines.append(f"X-Gmail-Labels: {labels}")
    lines += ["", f"Body of message {n}: {subject}.", ""]
    return "\n".join(lines) + "\n"


def bare(n, subject):
    """A message file without the mbox envelope line (Maildir, .eml)."""
    return message(n, subject).split("\n", 1)[1]


def write_zip(name, entries, zip64=()):
    path = os.path.join(HERE, name)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for entry, data in entries:
            info = zipfile.ZipInfo(entry, date_time=DATE)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            if isinstance(data, str):
                data = data.encode()
            with zf.open(info, "w", force_zip64=entry in zip64) as out:
                out.write(data)
    return path


def gzip_bytes(data):
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0, filename="") as gz:
        gz.write(data)
    return buf.getvalue()


def write_file(rel, data):
    path = os.path.join(HERE, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data.encode() if isinstance(data, str) else data)


def main():
    all_mail = "Takeout/Mail/All mail Including Spam and Trash"
    write_zip(
        "takeout-20261201T000000Z-001.zip",
        [
            (f"{all_mail}-001.mbox", message(1, "Part one first", labels="Inbox,Important")
             + message(2, "Part one second", labels="Sent")),
            ("Takeout/Mail/Work.mbox", message(3, "Work only", labels="Work")),
        ],
        zip64={"Takeout/Mail/Work.mbox"},
    )
    write_zip(
        "takeout-20261201T000000Z-002.zip",
        [
            (f"{all_mail}-002.mbox", message(4, "Part two", labels="Inbox")),
            ("Takeout/Mail/User Settings/Filters.xml", "<feed/>\n"),
            ("Takeout/archive_browser.html", "<html></html>\n"),
        ],
    )
    two = write_zip(
        "takeout-two-mailboxes.zip",
        [
            ("Takeout/archive_browser.html", "<html></html>\n"),
            ("Takeout/Mail/Inbox.mbox", message(5, "Inbox first", labels="Inbox")
             + message(6, "Inbox second", labels="Inbox,Starred")),
            ("Takeout/Mail/User Settings/Filters.xml", "<feed/>\n"),
            ("Takeout/Mail/Work.mbox", message(7, "Work report", labels="Work")),
        ],
    )
    write_zip(
        "gzip-entry.zip",
        [
            ("Mail/Archive.mbox.gz", gzip_bytes((message(8, "Gzip entry one")
                                                 + message(9, "Gzip entry two")).encode())),
            ("__MACOSX/Mail/._Archive.mbox.gz", b"\x00\x05\x16\x07"),
        ],
    )
    write_zip("no-mailbox.zip", [("readme.txt", "Nothing here.\n"), ("photos/a.jpg", b"\xff\xd8\xff")])
    with open(two, "rb") as f:
        data = f.read()
    write_file("truncated.zip", data[: len(data) // 2])

    write_file("inbox.mbox.gz", gzip_bytes(message(10, "Gzip one").encode())
               + gzip_bytes(message(11, "Gzip two").encode()))

    line = ("A" * 99 + "\n").encode()
    big = message(12, "Large message").encode() + line * 400_000
    compressed = bytearray(gzip_bytes(big))
    compressed[-4:] = struct.pack("<I", 1024)
    write_file("understated.mbox.gz", bytes(compressed))

    root = os.path.join(HERE, "maildir")
    shutil.rmtree(root, ignore_errors=True)
    write_file("maildir/cur/1764583201.M1P100.example,S=200", bare(21, "Inbox read"))
    write_file("maildir/new/1764583202.M2P100.example", bare(22, "Inbox new"))
    write_file("maildir/tmp/1764583203.M3P100.example", bare(23, "Being delivered"))
    write_file("maildir/.Sent/cur/1764583204.M4P100.example", bare(24, "Sent reply"))
    write_file("maildir/.Archive.2020/cur/1764583205.M5P100.example", bare(25, "Archived 2020"))
    write_file("maildir/.Envoy&AOk-s/cur/1764583206.M6P100.example", bare(26, "Envoye"))
    write_file("maildir/Projects/Alpha/new/1764583207.M7P100.example", bare(27, "Project alpha"))
    write_file("maildir/dovecot-uidlist", "3 V1764583200 N8\n")
    write_file("maildir/loose.eml", bare(28, "Loose file"))


if __name__ == "__main__":
    main()
