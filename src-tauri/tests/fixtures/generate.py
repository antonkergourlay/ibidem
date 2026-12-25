#!/usr/bin/env python3
"""Generates the mbox fixtures of src-tauri/tests/fixtures (deterministic, no dependency).

Usage (from the repository root):  python3 -I src-tauri/tests/fixtures/generate.py

The generated files are committed; this script regenerates them byte for byte and documents
how the special bytes (CRLF, ISO-8859-1, line > 1 MB…) are produced.
See README.md for the content of each fixture.
"""

import base64
import datetime as dt
import os

HERE = os.path.dirname(os.path.abspath(__file__))

# Small realistic binary contents (valid headers, minimal content).
PNG_1X1 = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
)
PDF_MIN = (
    b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n"
    b"2 0 obj<</Type/Pages/Kids[]/Count 0>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n"
)
JPEG_MIN = bytes.fromhex("ffd8ffe000104a46494600010100000100010000ffd9")


def b64(data: bytes) -> str:
    raw = base64.b64encode(data).decode("ascii")
    return "\n".join(raw[i : i + 76] for i in range(0, len(raw), 76))


def write(name: str, data, newline: str = "\n") -> None:
    if isinstance(data, str):
        data = data.replace("\n", newline).encode("utf-8")
    with open(os.path.join(HERE, name), "wb") as fh:
        fh.write(data)


def asctime(when: dt.datetime) -> str:
    # asctime format of envelopes: day of the month on 2 characters, padded with a space.
    return when.strftime("%a %b ") + f"{when.day:2d}" + when.strftime(" %H:%M:%S %Y")


def rfc2822(when: dt.datetime) -> str:
    return when.strftime("%a, %d %b %Y %H:%M:%S ") + when.strftime("%z")


UTC = dt.timezone.utc


def simple_fixtures() -> None:
    write("empty-file.mbox", b"")

    write(
        "mboxrd-escaped-from.mbox",
        """From alice@example.com Mon Jan  1 10:00:00 2024
From: Alice <alice@example.com>
To: bob@example.com
Subject: mboxrd quoting
Date: Mon, 01 Jan 2024 10:00:00 +0000
Message-ID: <mboxrd-1@example.com>

Here is a quote:
>From the beginning, it was escaped once.
>>From here, escaped twice.
>>>From three levels.
Not escaped: a line with >From in the middle.

From bob@example.com Mon Jan  1 11:00:00 2024
From: Bob <bob@example.com>
To: alice@example.com
Subject: Re: mboxrd quoting
Date: Mon, 01 Jan 2024 11:00:00 +0000
Message-ID: <mboxrd-2@example.com>
In-Reply-To: <mboxrd-1@example.com>

Got it, thanks.
""",
    )

    write(
        "from-in-body.mbox",
        """From alice@example.com Tue Mar  5 08:00:00 2024
From: Alice <alice@example.com>
To: bob@example.com
Subject: From lines in the body
Date: Tue, 05 Mar 2024 08:00:00 +0000
Message-ID: <from-body-1@example.com>

Hello Bob,
From the archives of the project, here is the history.
Quoted envelope without a blank line before it:
From jane@example.org Wed Mar  6 09:00:00 2024
must stay in this message.

From here on, we do things differently (blank line before, but not an envelope).
The end.

From bob@example.com Tue Mar  5 09:00:00 2024
From: Bob <bob@example.com>
To: alice@example.com
Subject: Second message
Date: Tue, 05 Mar 2024 09:00:00 +0000
Message-ID: <from-body-2@example.com>

Second message.
""",
    )

    write(
        "crlf.mbox",
        """From a@example.com Wed Feb  7 10:00:00 2024
From: A <a@example.com>
To: b@example.com
Subject: CRLF one
Date: Wed, 07 Feb 2024 10:00:00 +0000
Message-ID: <crlf-1@example.com>

Body one
second line

From b@example.com Wed Feb  7 11:00:00 2024
From: B <b@example.com>
To: a@example.com
Subject: CRLF two
Date: Wed, 07 Feb 2024 11:00:00 +0000
Message-ID: <crlf-2@example.com>

Body two
>From escaped in CRLF

From c@example.com Wed Feb  7 12:00:00 2024
From: C <c@example.com>
To: a@example.com
Subject: CRLF three
Date: Wed, 07 Feb 2024 12:00:00 +0000
Message-ID: <crlf-3@example.com>

Body three
""",
        newline="\r\n",
    )

    write(
        "multipart-nested.mbox",
        f"""From alice@example.com Thu Apr 11 15:00:00 2024
From: Alice Martin <alice.martin@example.fr>
To: Bob Dupont <bob.dupont@example.com>
Subject: Nested report
Date: Thu, 11 Apr 2024 15:00:00 +0000
Message-ID: <nested-1@example.fr>
MIME-Version: 1.0
Content-Type: multipart/mixed; boundary="mixed-boundary"

This is a multi-part message in MIME format.

--mixed-boundary
Content-Type: multipart/alternative; boundary="alt-boundary"

--alt-boundary
Content-Type: text/plain; charset=utf-8
Content-Transfer-Encoding: quoted-printable

Hello Bob,

Here is the activity report r=C3=A9sum=C3=A9 (text version).

--alt-boundary
Content-Type: multipart/related; boundary="rel-boundary"

--rel-boundary
Content-Type: text/html; charset=utf-8

<html><head><style>p {{ color: red; }}</style></head><body>
<p>Hello Bob,</p><p>Here is the <b>activity report résumé</b> (HTML version).</p>
<img src="cid:chart@example.fr" alt="chart">
</body></html>

--rel-boundary
Content-Type: image/png; name="chart.png"
Content-Transfer-Encoding: base64
Content-ID: <chart@example.fr>

{b64(PNG_1X1)}
--rel-boundary--

--alt-boundary--

--mixed-boundary
Content-Type: application/pdf; name="report.pdf"
Content-Disposition: attachment; filename="report.pdf"
Content-Transfer-Encoding: base64

{b64(PDF_MIN)}
--mixed-boundary--
""",
    )

    # RFC 2047 encoded words: kept in French on purpose (accents, ISO-8859-1, UTF-8).
    write(
        "rfc2047-subjects.mbox",
        """From francois@example.fr Fri May 10 09:00:00 2024
From: =?UTF-8?Q?Fran=C3=A7ois_P=C3=A9rez?= <Francois.Perez@Example.FR>
To: =?ISO-8859-1?Q?Ren=E9e_Dub=F6is?= <renee@example.de>
Subject: =?UTF-8?B?UsOpdW5pb24gZGUgbCfDqXF1aXBlIOKAlCDDqXTDqSAyMDI0?=
Date: Fri, 10 May 2024 09:00:00 +0200
Message-ID: <rfc2047-1@example.fr>

Simple body.

From renee@example.de Fri May 10 10:00:00 2024
From: renee@example.de
To: francois@example.fr
Subject: =?ISO-8859-1?Q?Caf=E9_cr=E8me_=E0_la_terrasse?=
Date: Fri, 10 May 2024 10:00:00 +0200
Message-ID: <rfc2047-2@example.de>

Simple body.

From francois@example.fr Fri May 10 11:00:00 2024
From: =?utf-8?b?w4lsb8Ovc2U=?= <eloise@example.fr>
To: renee@example.de
Subject: =?UTF-8?Q?Premi=C3=A8re_partie?= =?UTF-8?Q?_et_suite_=E2=9C=93?=
Date: Fri, 10 May 2024 11:00:00 +0200
Message-ID: <rfc2047-3@example.fr>

Simple body.
""",
    )

    # Legacy 8-bit charsets: the bodies stay in French on purpose (accents, €, ’, œ).
    latin1 = (
        b"From papa@example.fr Sat Jun  1 08:00:00 2024\n"
        b"From: Papa <papa@example.fr>\n"
        b"To: me@example.net\n"
        b"Subject: News from home\n"
        b"Date: Sat, 01 Jun 2024 08:00:00 +0200\n"
        b"Message-ID: <latin1-1@example.fr>\n"
        b"MIME-Version: 1.0\n"
        b"Content-Type: text/plain; charset=ISO-8859-1\n"
        b"Content-Transfer-Encoding: 8bit\n"
        b"\n" + "Voilà le résumé : l'été est arrivé, à bientôt.\n".encode("latin-1") + b"\n"
        b"From shop@example.com Sat Jun  1 09:00:00 2024\n"
        b"From: Shop <shop@example.com>\n"
        b"To: me@example.net\n"
        b"Subject: Your invoice\n"
        b"Date: Sat, 01 Jun 2024 09:00:00 +0200\n"
        b"Message-ID: <cp1252-1@example.com>\n"
        b"MIME-Version: 1.0\n"
        b"Content-Type: text/plain; charset=windows-1252\n"
        b"Content-Transfer-Encoding: 8bit\n"
        b"\n" + "Coût : 50 € — l’œuvre complète.\n".encode("cp1252")
    )
    write("legacy-charsets.mbox", latin1)

    def mime_word(text: str, charset: str, codec: str) -> str:
        return f"=?{charset}?B?{base64.b64encode(text.encode(codec)).decode('ascii')}?="

    def cjk_message(sender, when, msg_id, subject, name, charset, codec, body, cte) -> bytes:
        return (
            f"From {sender} {when}\n"
            f"From: {mime_word(name, charset, codec)} <{sender}>\n"
            "To: me@example.net\n"
            f"Subject: {mime_word(subject, charset, codec)}\n"
            f"Message-ID: <{msg_id}>\n"
            "MIME-Version: 1.0\n"
            f"Content-Type: text/plain; charset={charset}\n"
            f"Content-Transfer-Encoding: {cte}\n"
            "\n"
        ).encode("ascii") + body.encode(codec) + b"\n"

    cjk = b"\n".join(
        [
            cjk_message("yamada@example.jp", "Mon Jun  3 08:00:00 2024", "iso2022jp-1@example.jp",
                        "件名", "山田", "ISO-2022-JP", "iso2022_jp", "こんにちは、世界。", "7bit"),
            cjk_message("wang@example.cn", "Mon Jun  3 09:00:00 2024", "gb2312-1@example.cn",
                        "主题", "王伟", "GB2312", "gb2312", "你好世界", "8bit"),
            cjk_message("sato@example.jp", "Mon Jun  3 10:00:00 2024", "sjis-1@example.jp",
                        "お知らせ", "佐藤", "Shift_JIS", "shift_jis", "ありがとうございます", "8bit"),
            cjk_message("kim@example.kr", "Mon Jun  3 11:00:00 2024", "euckr-1@example.kr",
                        "안내", "김민수", "EUC-KR", "euc_kr", "안녕하세요", "8bit"),
            cjk_message("chen@example.tw", "Mon Jun  3 12:00:00 2024", "big5-1@example.tw",
                        "通知", "陳美玲", "Big5", "big5", "謝謝你的幫忙", "8bit"),
        ]
    )
    write("cjk-charsets.mbox", cjk)

    write(
        "attachments.mbox",
        f"""From alice@example.com Mon Jul  1 10:00:00 2024
From: Alice <alice@example.com>
To: bob@example.com
Subject: Resume and cover letter
Date: Mon, 01 Jul 2024 10:00:00 +0000
Message-ID: <att-1@example.com>
MIME-Version: 1.0
Content-Type: multipart/mixed; boundary="b1"

--b1
Content-Type: text/plain; charset=utf-8

Please find my resume attached.

--b1
Content-Type: application/pdf
Content-Disposition: attachment;
 filename*=UTF-8''r%C3%A9sum%C3%A9%20final%202024.pdf
Content-Transfer-Encoding: base64

{b64(PDF_MIN)}
--b1
Content-Type: text/plain; charset=utf-8; name="notes.txt"
Content-Disposition: attachment; filename="notes.txt"

Some plain text notes, as an attachment.

--b1
Content-Type: application/octet-stream
Content-Disposition: attachment;
 filename*0*=UTF-8''cover%20letter%20;
 filename*1*=for%20the%20caf%C3%A9.docx
Content-Transfer-Encoding: base64

{b64(b"PK fake docx content")}
--b1--

From newsletter@example.com Mon Jul  1 11:00:00 2024
From: Newsletter <newsletter@example.com>
To: bob@example.com
Subject: Invoice and inline logo
Date: Mon, 01 Jul 2024 11:00:00 +0000
Message-ID: <att-2@example.com>
MIME-Version: 1.0
Content-Type: multipart/related; boundary="r1"

--r1
Content-Type: text/html; charset=utf-8

<html><body><img src="cid:logo@example.com"><p>Your monthly invoice is available.</p></body></html>

--r1
Content-Type: image/png; name="logo.png"
Content-Transfer-Encoding: base64
Content-ID: <logo@example.com>

{b64(PNG_1X1)}
--r1
Content-Type: application/pdf; name="invoice.pdf"
Content-Disposition: inline; filename="invoice.pdf"
Content-ID: <invoice@example.com>
Content-Transfer-Encoding: base64

{b64(PDF_MIN)}
--r1--
""",
    )

    write(
        "dates.mbox",
        """From someone@example.com Tue Aug 13 14:15:16 2024
From: Someone <someone@example.com>
To: other@example.com
Subject: No Date header
Message-ID: <date-missing@example.com>

No Date, falling back to the envelope.

From someone@example.com Wed Aug 14 07:08:09 2024
From: Someone <someone@example.com>
To: other@example.com
Subject: Invalid date
Date: sometime around noon
Message-ID: <date-invalid@example.com>

Unreadable date, falling back to the envelope.

From someone@example.com Thu Aug 15 00:00:00 2024
From: Someone <someone@example.com>
To: other@example.com
Subject: Valid date with time zone
Date: Tue, 05 Mar 2024 14:30:00 +0100
Message-ID: <date-valid@example.com>

The header date takes precedence over the envelope.
""",
    )

    write(
        "duplicate-message-id.mbox",
        """From a@example.com Thu Sep 12 10:00:00 2024
From: A <a@example.com>
To: b@example.com
Subject: First copy
Date: Thu, 12 Sep 2024 10:00:00 +0000
Message-ID: <same-id@example.com>

One.

From a@example.com Thu Sep 12 10:05:00 2024
From: A <a@example.com>
To: b@example.com
Subject: Second copy
Date: Thu, 12 Sep 2024 10:05:00 +0000
Message-ID: <same-id@example.com>

Two.
""",
    )

    # Labels of a French Gmail export, kept on purpose: accents, French system labels
    # (`Envoyés`, `Ouvert`), duplicates, spaces, empty label, quoted label with a comma.
    write(
        "gmail-labels.mbox",
        """From 1790000000000000001@xxx Tue Oct  1 08:00:00 +0000 2024
X-GM-THRID: 1790000000000000001
X-Gmail-Labels: Inbox,Important,Catégorie: Réseaux sociaux
From: Network <notification@social.example>
To: me@example.net
Subject: You have 3 new notifications
Date: Tue, 01 Oct 2024 08:00:00 +0000
Message-ID: <labels-1@social.example>

Notifications.

From 1790000000000000002@xxx Tue Oct  1 09:00:00 +0000 2024
X-GM-THRID: 1790000000000000002
X-Gmail-Labels: Ouvert, Inbox,Inbox ,"Projets, perso",Envoyés,  ,Important
From: Me <me@example.net>
To: friend@example.org
Subject: Labels with duplicates and a quoted comma
Date: Tue, 01 Oct 2024 09:00:00 +0000
Message-ID: <labels-2@example.net>

Labels.
""",
    )

    write(
        "empty-message.mbox",
        """From nobody@example.com Mon Nov  4 10:00:00 2024

From headers-only@example.com Mon Nov  4 11:00:00 2024
From: Headers Only <headers-only@example.com>
Subject: No body

From normal@example.com Mon Nov  4 12:00:00 2024
From: Normal <normal@example.com>
Subject: Normal
Date: Mon, 04 Nov 2024 12:00:00 +0000

Normal body.
""",
    )

    write(
        "non-utf8.mbox",
        b"From weird@example.com Tue Nov  5 10:00:00 2024\n"
        b"From: Weird \xff\xfe <weird@example.com>\n"
        b"To: me@example.net\n"
        b"Subject: Invalid \xe9\xff bytes\n"
        b"Date: Tue, 05 Nov 2024 10:00:00 +0000\n"
        b"Message-ID: <non-utf8@example.com>\n"
        b"Content-Type: text/plain; charset=utf-8\n"
        b"\n"
        b"Caf\xe9 \xc3\x28 invalid na\xc3\xafve sequence \xff\xfe\x00 end.\n",
    )

    long_body = "a" * (1024 * 1024 + 4096)
    write(
        "long-line.mbox",
        f"""From big@example.com Wed Nov  6 10:00:00 2024
From: Big <big@example.com>
To: me@example.net
Subject: Giant line
Date: Wed, 06 Nov 2024 10:00:00 +0000
Message-ID: <long-line@example.com>

{long_body}
END-OF-LONG-LINE

From small@example.com Wed Nov  6 11:00:00 2024
From: Small <small@example.com>
To: me@example.net
Subject: After the giant line
Date: Wed, 06 Nov 2024 11:00:00 +0000
Message-ID: <after-long-line@example.com>

Small.
""",
    )

    write(
        "leading-garbage.mbox",
        """This file was exported by SomeTool 1.0
X-Folder-Name: Archives

From a@example.com Thu Nov  7 10:00:00 2024
From: A <a@example.com>
Subject: After leading garbage
Date: Thu, 07 Nov 2024 10:00:00 +0000

One.

From b@example.com Thu Nov  7 11:00:00 2024
From: B <b@example.com>
Subject: Second
Date: Thu, 07 Nov 2024 11:00:00 +0000

Two.
""",
    )

    write(
        "bom.mbox",
        b"\xef\xbb\xbf"
        + """From a@example.com Fri Nov  8 10:00:00 2024
From: A <a@example.com>
Subject: File with BOM
Date: Fri, 08 Nov 2024 10:00:00 +0000

Body.
""".encode(),
    )

    write(
        "no-final-newline.mbox",
        """From a@example.com Sat Nov  9 10:00:00 2024
From: A <a@example.com>
Subject: First
Date: Sat, 09 Nov 2024 10:00:00 +0000

One.

From b@example.com Sat Nov  9 11:00:00 2024
From: B <b@example.com>
Subject: Last without final newline
Date: Sat, 09 Nov 2024 11:00:00 +0000

No final newline""",
    )

    write(
        "envelope-variants.mbox",
        """From 1234567890123456789@xxx Mon Jan 01 00:00:00 +0000 2024
From: Gmail <g@example.com>
Subject: Gmail Takeout envelope

One.

From - Mon Jan 01 00:00:00 2024
From: Thunderbird <t@example.com>
Subject: Thunderbird envelope

Two.

From MAILER-DAEMON Fri Jul  8 12:08:34 2011
From: Mail Delivery System <MAILER-DAEMON@example.com>
Subject: MAILER-DAEMON envelope

Three.

From user@example.com Sat Jan  3 01:05:34 1996
From: User <user@example.com>
Subject: Classic envelope

Four.
""",
    )

    # Thunderbird folder that was not compacted: deleted messages stay in the file with the
    # 0x0008 ("expunged") bit of X-Mozilla-Status.
    write(
        "thunderbird-expunged.mbox",
        """From - Mon Jan 01 00:00:00 2024
X-Mozilla-Status: 0001
X-Mozilla-Status2: 00800008
From: Kept <kept@example.com>
Subject: Kept read
Message-ID: <tb-0@example.com>

Zero: kept (X-Mozilla-Status2 is not X-Mozilla-Status).

From - Tue Jan 02 00:00:00 2024
X-Mozilla-Status: 0009
From: Deleted <deleted@example.com>
Subject: Deleted read
Message-ID: <tb-1@example.com>

One: deleted (expunged + read), keyword vanishedghost.

From - Wed Jan 03 00:00:00 2024
From: No status <nostatus@example.com>
Subject: No status
Message-ID: <tb-2@example.com>

Two: no Mozilla header, kept.

From - Thu Jan 04 00:00:00 2024
x-mozilla-status:   0008\r
From: Deleted <deleted@example.com>
Subject: Deleted unread
Message-ID: <tb-3@example.com>

Three: deleted (lowercase header), keyword vanishedghost.

From - Fri Jan 05 00:00:00 2024
X-Mozilla-Status: zz08
From: Invalid <invalid@example.com>
Subject: Invalid status
Message-ID: <tb-4@example.com>

Four: unreadable value, kept.
""",
    )


# --------------------------------------------------------------------------------------
# gmail-takeout-sample.mbox: 30 plausible messages (see README.md)
# --------------------------------------------------------------------------------------

OWNER = ("Sam Owner", "sam.owner@example.net")
ALICE = ("Alice Martin", "alice.martin@example.fr")
BOB = ("Bob Dupont", "bob.dupont@example.com")
# Accented names: exercise RFC 2047 encoded senders and accent-insensitive search.
CLAIRE = ("Claire Lefèvre", "claire.lefevre@example.org")
DAVID = ("David Smith", "david.smith@example.co.uk")
EMMA = ("Emma García", "emma.garcia@example.es")
NEWS = ("Tech Weekly", "newsletter@techweekly.example")
GITHUB = ("GitHub", "notifications@github.example")
SOCIAL = ("Social Network", "notification@social.example")
SHOP = ("Online Shop", "orders@shop.example")
SPAM = ("Winner Dept", "prize@lottery.example")


def fmt_addr(person) -> str:
    name, addr = person
    if all(ord(c) < 128 for c in name):
        return f"{name} <{addr}>"
    encoded = base64.b64encode(name.encode("utf-8")).decode("ascii")
    return f"=?UTF-8?B?{encoded}?= <{addr}>"


def encode_subject(subject: str) -> str:
    if all(ord(c) < 128 for c in subject):
        return subject
    return "=?UTF-8?B?" + base64.b64encode(subject.encode("utf-8")).decode("ascii") + "?="


class Builder:
    def __init__(self) -> None:
        self.messages = []
        self.counter = 0

    def add(
        self,
        *,
        thread,
        sender,
        to,
        subject,
        when,
        labels,
        text=None,
        html=None,
        cc=(),
        msgid,
        reply_to_ids=(),
        attachments=(),
    ):
        self.counter += 1
        when = when.astimezone(UTC) if when.tzinfo else when.replace(tzinfo=UTC)
        envelope_id = 1_780_000_000_000_000_000 + self.counter
        envelope = f"From {envelope_id}@xxx " + when.strftime("%a %b %d %H:%M:%S +0000 %Y")
        headers = [
            f"X-GM-THRID: {thread}",
            "X-Gmail-Labels: " + ",".join(labels),
            "Delivered-To: " + OWNER[1],
            "MIME-Version: 1.0",
            "Date: " + rfc2822(when.astimezone(dt.timezone(dt.timedelta(hours=1)))),
            "From: " + fmt_addr(sender),
            "To: " + ", ".join(fmt_addr(p) for p in to),
        ]
        if cc:
            headers.append("Cc: " + ", ".join(fmt_addr(p) for p in cc))
        headers.append("Subject: " + encode_subject(subject))
        headers.append(f"Message-ID: <{msgid}>")
        if reply_to_ids:
            headers.append(f"In-Reply-To: <{reply_to_ids[-1]}>")
            headers.append("References: " + " ".join(f"<{i}>" for i in reply_to_ids))

        boundary_alt = f"alt-{self.counter:04d}"
        boundary_mix = f"mix-{self.counter:04d}"
        if text is not None and html is not None:
            body_ct = f'multipart/alternative; boundary="{boundary_alt}"'
            body = (
                f"--{boundary_alt}\nContent-Type: text/plain; charset=UTF-8\n"
                f"Content-Transfer-Encoding: 8bit\n\n{text}\n"
                f"--{boundary_alt}\nContent-Type: text/html; charset=UTF-8\n"
                f"Content-Transfer-Encoding: 8bit\n\n{html}\n"
                f"--{boundary_alt}--\n"
            )
        elif html is not None:
            body_ct = "text/html; charset=UTF-8"
            body = html + "\n"
        else:
            body_ct = "text/plain; charset=UTF-8"
            body = (text or "") + "\n"

        if attachments:
            headers.append(f'Content-Type: multipart/mixed; boundary="{boundary_mix}"')
            parts = [f"--{boundary_mix}\nContent-Type: {body_ct}\nContent-Transfer-Encoding: 8bit\n\n{body}"]
            for filename, mime, data in attachments:
                parts.append(
                    f"--{boundary_mix}\nContent-Type: {mime}; name=\"{filename}\"\n"
                    f"Content-Disposition: attachment; filename=\"{filename}\"\n"
                    f"Content-Transfer-Encoding: base64\n\n{b64(data)}\n"
                )
            body = "".join(parts) + f"--{boundary_mix}--\n"
        else:
            headers.append("Content-Type: " + body_ct)
            if not body_ct.startswith("multipart"):
                headers.append("Content-Transfer-Encoding: 8bit")

        # mboxrd: "From " lines of the body are escaped.
        body = "\n".join((">" + line) if line.lstrip(">").startswith("From ") else line for line in body.split("\n"))
        self.messages.append(envelope + "\n" + "\n".join(headers) + "\n\n" + body + "\n")




def takeout_sample() -> None:
    b = Builder()
    d = lambda month, day, hour, minute=0: dt.datetime(2024, month, day, hour, minute, tzinfo=UTC)  # noqa: E731

    # Thread 1: Atlas project kickoff meeting (4 messages)
    t1 = 1_781_000_000_000_000_001
    b.add(thread=t1, sender=ALICE, to=[OWNER], cc=[BOB], subject="Atlas project kickoff meeting",
          when=d(1, 8, 9, 15), labels=["Inbox", "Important", "Projects/Atlas"], msgid="atlas-1@example.fr",
          text="Hi Sam,\n\nCan you confirm you will attend the Atlas project kickoff meeting\n"
               "on Thursday at 2pm? Agenda: budget, schedule, hiring.\n\nAlice")
    b.add(thread=t1, sender=OWNER, to=[ALICE], cc=[BOB], subject="Re: Atlas project kickoff meeting",
          when=d(1, 8, 10, 2), labels=["Sent", "Projects/Atlas"], msgid="atlas-2@example.net",
          reply_to_ids=["atlas-1@example.fr"],
          text="Hi Alice,\n\nThursday 2pm works for me, I will be there.\n\nSam\n\n"
               "On Mon, Jan 8, 2024 at 10:15 AM, Alice Martin wrote:\n> Can you confirm you will attend?")
    b.add(thread=t1, sender=BOB, to=[ALICE, OWNER], subject="Re: Atlas project kickoff meeting",
          when=d(1, 8, 11, 30), labels=["Inbox", "Projects/Atlas"], msgid="atlas-3@example.com",
          reply_to_ids=["atlas-1@example.fr", "atlas-2@example.net"],
          text="I can only join from 3pm, sorry.\nFrom my side the budget is ready.\nBob",
          attachments=[("budget-atlas-2024.pdf", "application/pdf", PDF_MIN)])
    b.add(thread=t1, sender=ALICE, to=[OWNER, BOB], subject="Re: Atlas project kickoff meeting",
          when=d(1, 9, 8, 45), labels=["Inbox", "Important", "Projects/Atlas"], msgid="atlas-4@example.fr",
          reply_to_ids=["atlas-1@example.fr", "atlas-2@example.net", "atlas-3@example.com"],
          text="Perfect, thanks everyone. Minutes to follow after the kickoff.\nAlice",
          html="<p>Perfect, thanks everyone.</p><p>Minutes to follow after the <b>kickoff</b>.</p><p>Alice</p>")

    # Thread 2: Quarterly report Q3 (3 messages)
    t2 = 1_781_000_000_000_000_002
    b.add(thread=t2, sender=DAVID, to=[OWNER], subject="Quarterly report Q3",
          when=d(2, 12, 16, 0), labels=["Inbox", "Work"], msgid="q3-1@example.co.uk",
          text="Hi Sam,\n\nPlease find attached the quarterly report for Q3.\nRevenue is up 12%.\n\nBest,\nDavid",
          attachments=[("report-q3.pdf", "application/pdf", PDF_MIN)])
    b.add(thread=t2, sender=OWNER, to=[DAVID], subject="Re: Quarterly report Q3",
          when=d(2, 13, 9, 20), labels=["Sent", "Work"], msgid="q3-2@example.net",
          reply_to_ids=["q3-1@example.co.uk"],
          text="Thanks David, great numbers. Can we discuss the forecast on Friday?\nSam")
    b.add(thread=t2, sender=DAVID, to=[OWNER], subject="Re: Quarterly report Q3",
          when=d(2, 13, 17, 5), labels=["Inbox", "Work"], msgid="q3-3@example.co.uk",
          reply_to_ids=["q3-1@example.co.uk", "q3-2@example.net"],
          text="Friday works. I'll send an invite for 10am.\nDavid")

    # Thread 3: Holiday photos (2 messages)
    t3 = 1_781_000_000_000_000_003
    b.add(thread=t3, sender=CLAIRE, to=[OWNER], subject="Holiday photos",
          when=d(3, 2, 19, 30), labels=["Inbox", "Family"], msgid="photos-1@example.org",
          text="Hi!\n\nHere are a few photos of the beach in Biarritz. We had a great time!\n\nLove,\nClaire",
          attachments=[("beach-photo.jpg", "image/jpeg", JPEG_MIN), ("sunset.png", "image/png", PNG_1X1)])
    b.add(thread=t3, sender=OWNER, to=[CLAIRE], subject="Re: Holiday photos",
          when=d(3, 3, 10, 0), labels=["Sent", "Family"], msgid="photos-2@example.net",
          reply_to_ids=["photos-1@example.org"],
          text="Gorgeous! The sunset is stunning.\nSam")

    # Thread 4: Dinner on Saturday? (3 messages)
    t4 = 1_781_000_000_000_000_004
    b.add(thread=t4, sender=EMMA, to=[OWNER], subject="Dinner on Saturday?",
          when=d(4, 10, 18, 0), labels=["Inbox"], msgid="diner-1@example.es",
          text="Hi Sam, how about dinner at our place on Saturday night? Paella on the menu.\nEmma")
    b.add(thread=t4, sender=OWNER, to=[EMMA], subject="Re: Dinner on Saturday?",
          when=d(4, 10, 20, 15), labels=["Sent"], msgid="diner-2@example.net",
          reply_to_ids=["diner-1@example.es"],
          text="With pleasure! I'll bring dessert (tarte tatin).\nSam")
    b.add(thread=t4, sender=EMMA, to=[OWNER], subject="Re: Dinner on Saturday?",
          when=d(4, 11, 8, 0), labels=["Inbox"], msgid="diner-3@example.es",
          reply_to_ids=["diner-1@example.es", "diner-2@example.net"],
          text="Great, see you at 8pm. Address: 12 Lilac Street, Lyon.\nEmma")

    # Newsletters (5 HTML-only messages, no thread)
    topics = [
        ("Top 10 tech trends of 2024", "artificial intelligence, Rust and WebAssembly"),
        ("Cybersecurity: good habits", "passwords, two-factor authentication"),
        ("Special report: the sovereign cloud", "European hosting and GDPR"),
        ("Rust 1.80 is out", "what is new in the compiler and Cargo"),
        ("Your weekly digest", "the most read articles of the week"),
    ]
    for i, (title, desc) in enumerate(topics, start=1):
        b.add(thread=1_781_000_000_000_000_100 + i, sender=NEWS, to=[OWNER], subject=title,
              when=d(5, i * 3, 7, 0), labels=["Category Promotions", "Newsletters"],
              msgid=f"news-{i}@techweekly.example",
              html=f"<html><head><title>{title}</title><style>.x{{color:#333}}</style></head>"
                   f"<body><h1>{title}</h1><p>In this issue: {desc}.</p>"
                   f"<p><a href=\"https://techweekly.example/unsubscribe\">Unsubscribe</a></p></body></html>")

    # GitHub notifications (4 messages, one thread)
    t6 = 1_781_000_000_000_000_006
    gh_ids = []
    for i, (who, txt) in enumerate([
        ("octocat", "Opening a mbox file with zero messages crashes the viewer."),
        ("alice-m", "I can reproduce on macOS 14 with an empty file."),
        ("bob-d", "Fixed in #43, the splitter now returns no message for empty input."),
        ("octocat", "Closed via #43. Thanks!"),
    ], start=1):
        msgid = f"atlas/issues/42/{i}@github.example"
        b.add(thread=t6, sender=GITHUB, to=[OWNER],
              subject=("" if i == 1 else "Re: ") + "[atlas] Fix crash on empty mbox (#42)",
              when=d(6, 1, 9 + i, 0), labels=["Inbox", "GitHub"], msgid=msgid,
              reply_to_ids=tuple(gh_ids),
              text=f"@{who} commented:\n\n{txt}\n\n-- \nReply to this email directly or view it on GitHub.")
        gh_ids.append(msgid)

    # Social network (3 messages)
    for i, txt in enumerate([
        "Emma García liked your photo.",
        "You have 3 new invitations.",
        "Bob Dupont commented on your post: \"Well done!\"",
    ], start=1):
        b.add(thread=1_781_000_000_000_000_200 + i, sender=SOCIAL, to=[OWNER], subject=txt.split(".")[0][:60],
              when=d(7, 5 + i, 12, 0), labels=["Category Social"], msgid=f"social-{i}@social.example",
              text=txt, html=f"<p>{txt}</p>")

    # Orders (3 messages, one PDF invoice)
    b.add(thread=1_781_000_000_000_000_301, sender=SHOP, to=[OWNER], subject="Order #1234 confirmed",
          when=d(8, 20, 14, 0), labels=["Inbox", "Purchases"], msgid="order-1234@shop.example",
          text="Thank you for your order #1234: wireless headphones, €89.90.\nExpected delivery on August 23.",
          attachments=[("invoice-1234.pdf", "application/pdf", PDF_MIN)])
    b.add(thread=1_781_000_000_000_000_302, sender=SHOP, to=[OWNER], subject="Your parcel is on its way",
          when=d(8, 21, 9, 0), labels=["Purchases"], msgid="ship-1234@shop.example",
          text="Your order #1234 has been shipped. Tracking number: FR123456789.")
    b.add(thread=1_781_000_000_000_000_303, sender=SHOP, to=[OWNER], subject="Your opinion matters",
          when=d(8, 25, 10, 0), labels=["Purchases", "Category Promotions"], msgid="review-1234@shop.example",
          html="<p>What do you think of your <i>wireless headphones</i>? Leave a review!</p>")

    # Miscellaneous (3 messages)
    b.add(thread=1_781_000_000_000_000_401, sender=SPAM, to=[OWNER], subject="You have WON 1,000,000 $$$",
          when=d(9, 1, 3, 33), labels=["Spam"], msgid="win-1@lottery.example",
          text="Congratulations! Send us your bank details to claim your prize.")
    b.add(thread=1_781_000_000_000_000_402, sender=OWNER, to=[DAVID], subject="Lunch tomorrow?",
          when=d(9, 10, 11, 0), labels=["Drafts"], msgid="draft-1@example.net",
          text="Hi David, are you free for lunch tomorrow around noon?")
    b.add(thread=1_781_000_000_000_000_403, sender=BOB, to=[OWNER], subject="Archive: lease agreement",
          when=d(9, 15, 15, 45), labels=["Archived", "Important"], msgid="lease-1@example.com",
          text="Here is the signed lease agreement, to keep.",
          attachments=[("lease-agreement.pdf", "application/pdf", PDF_MIN)])

    assert len(b.messages) == 30, len(b.messages)
    write("gmail-takeout-sample.mbox", "".join(b.messages))


def eml_fixtures() -> None:
    """Message files for the import of `.eml` / `.emlx` sources (`src-tauri/src/import/`)."""
    os.makedirs(os.path.join(HERE, "eml"), exist_ok=True)
    write(
        "eml/simple.eml",
        """From: Alice Martin <alice@example.com>
To: Sam Owner <sam.owner@example.net>
Subject: Simple message
Date: Tue, 02 Jan 2024 10:00:00 +0100
Message-ID: <simple-1@example.com>
Content-Type: text/plain; charset=utf-8

Hello Sam,

From the start, this line begins with From.
>From a quoted line, escaped once in mboxrd.

From bob@example.com Mon Jan  1 10:00:00 2024
The line above looks like an envelope after a blank line.
""",
    )
    write(
        "eml/crlf-bom.eml",
        b"\xef\xbb\xbf"
        + """Return-Path: <bounce@lists.example>
From: Bob Dupont <bob@example.com>
To: sam.owner@example.net
Subject: CRLF with a BOM
Date: Wed, 03 Jan 2024 08:30:00 +0000
Message-ID: <crlf-bom-1@example.com>

First line of the body.
Second line of the body.
""".replace("\n", "\r\n").encode("utf-8"),
    )
    message = """From: Claire Lefevre <claire@example.org>
To: sam.owner@example.net
Subject: Apple Mail message
Date: Thu, 04 Jan 2024 18:45:00 +0100
Message-ID: <emlx-1@example.org>

Sent from Apple Mail, stored as an emlx file.
""".encode("utf-8")
    plist = (
        b'<?xml version="1.0" encoding="UTF-8"?>\n'
        b'<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" '
        b'"http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n'
        b'<plist version="1.0">\n<dict>\n\t<key>flags</key>\n\t<integer>8590195713</integer>\n'
        b"</dict>\n</plist>\n"
    )
    write("eml/apple.emlx", str(len(message)).encode("ascii") + b"        \n" + message + plist)
    write("eml/not-mail.eml", "These are plain notes, not an email.\nSecond line.\n")


if __name__ == "__main__":
    simple_fixtures()
    takeout_sample()
    eml_fixtures()
    print("fixtures generated in", HERE)
