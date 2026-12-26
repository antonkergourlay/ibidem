"""Fabrique de faux exports pour les essais d'Ibidem. Usage : python3 genere_exports.py DOSSIER [NB_MAILS_GROS]
Tout est inventé (adresses en .example)."""
import base64, os, random, struct, sys, zipfile, zlib
from email.utils import format_datetime
from datetime import datetime, timedelta, timezone
R = random.Random(42)
OUT = sys.argv[1]; NBIG = int(sys.argv[2]) if len(sys.argv) > 2 else 100000
os.makedirs(OUT, exist_ok=True)
T0 = datetime(2026, 12, 20, 9, 0, tzinfo=timezone.utc)
MOI = "Camille Martin <camille.martin@exemple.example>"
GENS = ["Lucie Bernard <lucie@atelier.example>", "Noé Lefèvre <noe.lefevre@famille.example>", "Énora Le Goff <enora@voile.example>",
        "Garage du Port <contact@garageduport.example>", "Électricité Claire <factures@electricite-claire.example>",
        "Mairie de Kerbihan <accueil@kerbihan.example>", "Dr François Çelik <secretariat@cabinet-celik.example>", "Boutique Plume <news@plume.example>"]
MOTS = "réunion facture voyage été hôtel garçon forêt dossier contrat rendez-vous œuvre naïf Noël devis chantier photo recette jardin billet train bateau école impôts assurance vacances travaux cuisine piscine musique livre".split()
def b2047(s):
    return s if s.isascii() else "=?UTF-8?B?" + base64.b64encode(s.encode()).decode() + "?="
def adr(s):
    n, a = s.rsplit(" <", 1); return b2047(n) + " <" + a
def date(i): return T0 - timedelta(hours=5 * i, minutes=R.randrange(60))
def msg(i, body, subj, frm=None, to=MOI, ctype="text/plain; charset=utf-8", labels="Boîte de réception", extra="", cte="8bit", d=None, mid=None, enc="utf-8"):
    d = d or date(i); frm = frm or GENS[i % len(GENS)]
    h = f"From {1000000000000000000 + i}@xxx {d.strftime('%a %b %d %H:%M:%S +0000 %Y')}\nX-GM-THRID: {1000000000000000000 + i}\nX-Gmail-Labels: {b2047(labels)}\n"
    h += f"From: {adr(frm)}\nTo: {adr(to)}\nSubject: {b2047(subj)}\nDate: {format_datetime(d)}\nMessage-ID: <{mid or f'm{i}@faux.example'}>\nMIME-Version: 1.0\nContent-Type: {ctype}\nContent-Transfer-Encoding: {cte}\n{extra}\n"
    b = body if isinstance(body, bytes) else body.encode(enc)
    return h.encode() + b + b"\n\n"
def phrase(n): return " ".join(R.choice(MOTS) for _ in range(n)).capitalize() + "."
def b64(b): return base64.encodebytes(b).decode()
def png(w=40, h=30, c=(200, 60, 60)):
    raw = b"".join(b"\0" + bytes(c) * w for _ in range(h))
    ch = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + ch(b"IDAT", zlib.compress(raw)) + ch(b"IEND", b"")
def multi(parts, kind="mixed", bnd="LIM"):
    return "".join(f"--{bnd}\n{h}\n\n{b}\n" for h, b in parts) + f"--{bnd}--\n"
def pj(i, subj, files, texte="Voir les pièces jointes.", **k):
    ps = [("Content-Type: text/plain; charset=utf-8", texte)]
    for name, typ, data in files:
        disp = f'attachment; filename="{name}"' if name and name.isascii() else ("attachment" if not name else "attachment; filename*=UTF-8''" + "".join(f"%{x:02X}" for x in name.encode()))
        ps.append((f"Content-Type: {typ}\nContent-Disposition: {disp}\nContent-Transfer-Encoding: base64", b64(data)))
    return msg(i, multi(ps), subj, ctype='multipart/mixed; boundary="LIM"', **k)
def docx(t):
    import io; f = io.BytesIO()
    with zipfile.ZipFile(f, "w") as z:
        z.writestr("[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
        z.writestr("word/document.xml", f'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:body></w:document>')
    return f.getvalue()
def pdf(t): return f"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>endobj\n4 0 obj<</Length {len(t)+35}>>stream\nBT /F1 18 Tf 20 100 Td ({t}) Tj ET\nendstream endobj\n5 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj\ntrailer<</Root 1 0 R>>\n".encode()
def ecrit(nom, blocs):
    with open(os.path.join(OUT, nom), "wb") as f:
        for b in blocs: f.write(b)

# 1. petit : fils, libellés, encodages
L = ["Boîte de réception", "Boîte de réception,Non lus", "Envoyés", "Boîte de réception,Messages suivis", "Famille,Boîte de réception", "Factures", "Archivés", "Spam"]
petit = []
for i in range(40):
    l = L[i % len(L)]
    k = dict(labels=l)
    if l == "Envoyés": k |= dict(frm=MOI, to=GENS[i % 7])
    petit.append(msg(i, phrase(60) + f"\n\nRéférence dossier-{i:03d}.", f"{phrase(4)[:-1]} n° {i}", **k))
petit += [
    msg(41, "Café, garçon, cœur, 45 €".encode("cp1252"), "Encodage windows-1252", ctype="text/plain; charset=windows-1252"),
    msg(42, "Été à la forêt, ça marche".encode("latin-1"), "Encodage latin-1", ctype="text/plain; charset=iso-8859-1"),
    msg(43, "<html><body><p>Élève modèle, prix 45 €</p></body></html>".encode("cp1252"), "HTML sans encodage annoncé", ctype="text/html"),
    msg(44, "=C3=89t=C3=A9 2026 =E2=82=AC =\nsuite de ligne", "Quoted-printable", cte="quoted-printable"),
    msg(45, "日本語のメール。Привет мир. مرحبا بالعالم 👩‍👩‍👧 🎉", "日本語 Привет مرحبا 🎉"),
    msg(46, "e\u0301te\u0301 de\u0301compose\u0301", "Accents décomposés : e\u0301te\u0301"),
    msg(47, "Sujet vide", ""),
    msg(48, "Sujet " + "très " * 200 + "long", "Un objet " + "vraiment " * 60 + "très long"),
    msg(49, "motsansespace" * 400, "Mot sans espace " + "A" * 300),
    msg(50, "Lien https://exemple.example/tres/long/" + "x" * 500 + " et http://autre.example.", "Lien très long"),
    msg(51, "Bonjour, <script>alert(1)</script> & <b>pas gras</b> &eacute;", "Balises <b>dans</b> l'objet & co"),
    msg(52, "Ligne avec From au début\n>From quelqu'un\n>>From cité\n", "Lignes From échappées"),
]
fil = "fil0@faux.example"
for n in range(6):
    ex = "" if n == 0 else f"In-Reply-To: <{fil}>\nReferences: <{fil}>\n"
    petit.append(msg(60 + n, f"Réponse {n} : d'accord pour samedi.\n\n> message cité\n> encore", ("" if n == 0 else "Re: ") + "Week-end à la mer", frm=GENS[n % 3], extra=ex, mid=fil if n == 0 else None, d=T0 - timedelta(days=3, hours=-n)).replace(f"X-GM-THRID: {1000000000000000060 + n}".encode(), b"X-GM-THRID: 1000000000000000060"))
ecrit("petit.mbox", petit)
# 2. pièces jointes
ecrit("pieces-jointes.mbox", [
    pj(200, "Contrat en PDF", [("contrat.pdf", "application/pdf", pdf("Contrat numero 4821 ornithorynque"))]),
    pj(201, "Document Word", [("Devis été.docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document", docx("Devis de la véranda pamplemousse"))]),
    pj(202, "Pièce jointe sans nom", [("", "application/octet-stream", b"abc")]),
    pj(203, "Même nom deux fois", [("photo.png", "image/png", png()), ("photo.png", "image/png", png(c=(0, 0, 200)))]),
    pj(204, "Nom piégé", [("../../../etc/passwd", "text/plain", b"piege"), ("C:\\Windows\\x.exe", "application/x-msdownload", b"MZ"), ("CON.txt", "text/plain", b"con"), ("a" * 300 + ".txt", "text/plain", b"long"), ("fin.\u202egpj.exe", "application/octet-stream", b"MZ")]),
    pj(205, "Vingt-cinq pièces jointes", [(f"fichier-{n:02d}.txt", "text/plain", f"contenu {n} kiwi{n}".encode()) for n in range(25)]),
    pj(206, "Pièce jointe vide", [("vide.txt", "text/plain", b"")]),
    pj(207, "Pièce jointe de 40 Mo", [("gros.bin", "application/octet-stream", R.randbytes(40_000_000))]),
    pj(208, "Message transféré", [("transfert.eml", "message/rfc822", b"Subject: interne\nFrom: a@b.example\n\nTexte interne")]),
    msg(209, multi([("Content-Type: text/html; charset=utf-8", '<p>Image dans le texte :</p><img src="cid:im1"><p>fin</p>'), ('Content-Type: image/png\nContent-ID: <im1>\nContent-Disposition: inline; filename="im.png"\nContent-Transfer-Encoding: base64', b64(png(300, 200)))]), "Image dans le mail", ctype='multipart/related; boundary="LIM"'),
])
# 3. HTML lourd
tab = lambda n: "<table border=0 cellpadding=4><tr><td>" * n + "cœur du tableau" + "</td></tr></table>" * n
big = "<html><body>" + "".join(f'<table width=600 style="background:#{(i*37)%4096:03x}"><tr><td style="color:#fff">Article {i} : {phrase(12)}</td><td><a href="https://plume.example/{i}">Voir</a></td></tr></table>' for i in range(12000)) + "</body></html>"
ecrit("html-lourd.mbox", [
    msg(300, big, f"Lettre HTML de {len(big)//1000} ko", ctype="text/html; charset=utf-8"),
    msg(301, "<html><body>" + tab(900) + "</body></html>", "900 tableaux imbriqués", ctype="text/html; charset=utf-8"),
    msg(302, f'<img src="data:image/png;base64,{base64.b64encode(png(2000,1500)+R.randbytes(8_000_000)).decode()}"><p>Après l\'image</p>', "Image intégrée de 8 Mo", ctype="text/html; charset=utf-8"),
    msg(303, '<style>body{position:fixed;background:#000;color:#000}*{animation:x 1s infinite}</style><script>parent.document.title="PIEGE"</script><img src=x onerror="parent.document.title=\'PIEGE\'"><iframe src="https://piege.example"></iframe><form action="https://piege.example"><input name=mdp><button>Valider</button></form><p>Texte noir sur noir</p><a href="javascript:alert(1)">lien js</a><img src="https://pisteur.example/p.gif">', "Mail piégé", ctype="text/html; charset=utf-8"),
    msg(304, '<table width=3000><tr>' + "".join(f"<td>colonne {i}</td>" for i in range(60)) + "</tr></table>", "Tableau de 3000 px", ctype="text/html; charset=utf-8"),
    msg(305, '<meta http-equiv="refresh" content="0;url=https://piege.example"><p>Texte</p><div style="height:100vh">plein</div>', "Redirection cachée", ctype="text/html; charset=utf-8"),
    msg(306, '<p>Seulement une image</p><p style="display:none">texte caché zibeline</p>', "HTML court", ctype="text/html; charset=utf-8"),
    msg(307, "<div>" * 50000 + "profond", "50 000 blocs non fermés", ctype="text/html; charset=utf-8"),
])
# 4. abîmés
rec = "".join(f'Content-Type: multipart/mixed; boundary="b{i}"\n\n--b{i}\n' for i in range(1500)) + "Content-Type: text/plain\n\nau fond"
ecrit("abime.mbox", [
    msg(400, "Bon mail avant", "Bon mail avant les abîmés"),
    msg(401, multi([("Content-Type: text/plain", "texte")]).replace("--LIM--", ""), "Multipart jamais fermé", ctype='multipart/mixed; boundary="LIM"'),
    msg(402, "!!!pas du base64!!! ééé\n@@@", "Base64 invalide", cte="base64"),
    msg(403, b"\0\0\0" + R.randbytes(5000).replace(b"\nFrom ", b""), "Octets au hasard"),
    b"From x Mon Jan 01 00:00:00 2026\n\n\n", b"From x Mon Jan 01 00:00:00 2026\npas un en-tete\nni ici\n\ncorps\n\n",
    msg(404, "date", "Date impossible").replace(b"\nDate: ", b"\nDate: 99 Foo 0000 "),
    msg(405, "sans date", "Sans date du tout").replace(b"\nDate: ", b"\nX-D: "),
    msg(406, "x", "Date en 1899", d=datetime(1899, 1, 1, tzinfo=timezone.utc)), msg(407, "x", "Date en 2099", d=datetime(2099, 1, 1, tzinfo=timezone.utc)),
    msg(408, "x", "En-tête de 2 Mo", extra="X-Long: " + "z" * 2_000_000 + "\n"),
    msg(409, "x", "5000 destinataires", extra="Cc: " + ",\n ".join(f"p{i}@liste.example" for i in range(5000)) + "\n"),
    msg(410, "x", "Encodage inconnu", ctype="text/plain; charset=klingon-8"), msg(411, "x", "Type inconnu", ctype="n'importe quoi"),
    msg(412, "").replace(b"Content-Type: text/plain; charset=utf-8\n", b"").replace(b"\n\n\n", b"\n" + rec.encode() + b"\n\n") if False else msg(412, "--a\n" + rec, "1500 niveaux imbriqués", ctype='multipart/mixed; boundary="a"'),
    msg(413, "x", "Expéditeur vide").replace(b"\nFrom: ", b"\nFrom: \nX-F: "),
    msg(414, "doublon", "Message en double", mid="dbl@faux.example"), msg(414, "doublon", "Message en double", mid="dbl@faux.example"),
    msg(415, "Bon mail après", "Bon mail après les abîmés"),
    msg(416, multi([("Content-Type: application/pdf; name=coupe.pdf\nContent-Transfer-Encoding: base64", b64(R.randbytes(9000)))])[:6000], "Coupé en plein milieu", ctype='multipart/mixed; boundary="LIM"'),
])
ecrit("crlf.mbox", [b"".join(petit[:10]).replace(b"\n", b"\r\n")])
ecrit("vide.mbox", [b""]); ecrit("pas-un-mbox.mbox", ["Ceci est une liste de courses.\nDu pain\n".encode()]); ecrit("hasard.mbox", [R.randbytes(300000)])
ecrit("utf16.mbox", [b"".join(petit[:3]).decode("utf-8").encode("utf-16")])
ecrit("mbox bizarre éà 'quote\" & #1.mbox", petit[:5])
# 5. zips
D = os.path.join(OUT, "zip"); os.makedirs(D, exist_ok=True)
with zipfile.ZipFile(f"{D}/takeout-20261220T090000Z-001.zip", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("Takeout/archive_browser.html", "<html></html>"); z.writestr("Takeout/Gmail/Tous les messages, y compris ceux du dossier Spam et de la corbeille.mbox", b"".join(petit)); z.writestr("Takeout/Gmail/Paramètres utilisateur/Filtres.json", "{}")
with zipfile.ZipFile(f"{D}/deux-boites.zip", "w") as z: z.writestr("Takeout/Mail/Famille.mbox", b"".join(petit[:9])); z.writestr("Takeout/Mail/Factures.mbox", b"".join(petit[5:20]))
with zipfile.ZipFile(f"{D}/sans-mail.zip", "w") as z: z.writestr("Takeout/Agenda/a.ics", "x")
with zipfile.ZipFile(f"{D}/chemin-piege.zip", "w") as z: z.writestr("../../../../tmp/PIEGE.mbox", b"".join(petit[:3]))
z = open(f"{D}/takeout-20261220T090000Z-001.zip", "rb").read()
open(f"{D}/zip-coupe.zip", "wb").write(z[:len(z) // 2]); open(f"{D}/faux-zip.zip", "wb").write(b"rien")
x = bytearray(z); x[len(x) // 3] ^= 0xFF; open(f"{D}/zip-abime.zip", "wb").write(x)
# 6. dossier d'eml
E_ = os.path.join(OUT, "eml"); os.makedirs(E_ + "/sous dossier", exist_ok=True)
for i, m in enumerate(petit[:12]): open(f"{E_}/{'sous dossier/' if i % 3 == 0 else ''}mail {i} é.eml", "wb").write(m.split(b"\n", 1)[1])
os.makedirs(OUT + "/dossier-vide", exist_ok=True)
# 7. gros
corps = [phrase(120) + "\n\n" + phrase(80) for _ in range(500)]
joint = [base64.encodebytes(R.randbytes(150_000)).decode() for _ in range(12)]
def gros():
    for i in range(NBIG):
        d = T0 - timedelta(minutes=37 * i); s = f"{phrase(3)[:-1]} {i}"
        c = corps[i % 500] + f"\nNuméro unique zz{i:06d}."
        if i % 25 == 0: yield msg(i, multi([("Content-Type: text/plain; charset=utf-8", c), (f'Content-Type: image/jpeg\nContent-Disposition: attachment; filename="photo{i}.jpg"\nContent-Transfer-Encoding: base64', joint[i % 12])]), s, ctype='multipart/mixed; boundary="LIM"', d=d, labels=L[i % 8])
        elif i % 3 == 0: yield msg(i, "<html><body><div style='font-family:Arial'>" + "".join(f"<p>{x}</p>" for x in c.split(". ")) + "</div></body></html>", s, ctype="text/html; charset=utf-8", d=d, labels=L[i % 8])
        else: yield msg(i, c, s, d=d, labels=L[i % 8], frm=f"Personne {i%997} <p{i%997}@liste.example>")
if NBIG: ecrit("gros.mbox", gros())
