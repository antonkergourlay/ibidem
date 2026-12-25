#!/usr/bin/env python3
"""Fixtures of the local model (meaning search), generated deterministically.

Run from the repository root (Python standard library only):

    python3 -I src-tauri/tests/fixtures/model/generate.py [--full-tokenizer PATH]

It writes, next to this script:

- ``fake/tokenizer.json`` and ``fake/model.safetensors``: a tiny static model of dimension 8
  whose vectors make the expected neighbours obvious. Concept words of each topic share one
  axis, in English and in French (finance, meetings, software, travel), in lowercase and with a
  capital first letter; every other piece points to the noise axes 4 to 7. The tokenizer has the normalizers of the real model without the
  precompiled charsmap (punctuation isolated, white space collapsed, stripped) and a Metaspace
  pre-tokenizer. The table is int8 with one scale per row in ``weights``, like the real model.
- ``tokenizer-mini.json`` (only with ``--full-tokenizer``, the pinned ``tokenizer.json`` of
  potion-multilingual-128M): the real normalizers, precompiled charsmap included, the real
  pre-tokenizer, and a Unigram model reduced to ``[PAD]``, ``[UNK]`` and the 3,000 pieces with the
  best scores (ids renumbered in that order).
- ``mini-texts.json``: the texts whose ids ``expected-ids.json`` (mini tokenizer),
  ``expected-ids-fake.json`` (fake model) and ``expected-ids-full.json`` (full model) record. The
  expected ids are produced by the ``tokenizers`` crate 0.23.2 (``expected_ids.rs``, see
  ``README.md``), never by the app.
"""

import argparse
import json
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
DIM = 8
META = "▁"

# Topic words, in English and in French, by axis.
TOPICS = {
    0: ["invoice", "invoices", "facture", "factures", "bill", "payment", "paiement", "paid",
        "payer", "receipt", "amount", "montant", "accounting", "comptabilité"],
    1: ["meeting", "meetings", "réunion", "agenda", "call", "kickoff", "lancement",
        "rendez", "conference", "planning", "schedule"],
    2: ["rust", "release", "version", "compiler", "programming", "programmation", "langage",
        "language", "software", "logiciel", "crash", "bug", "plante", "code"],
    3: ["flight", "vol", "airport", "aéroport", "trip", "voyage", "hotel", "hôtel", "train",
        "cancelled", "annulé", "booking", "réservation"],
}
# Frequent words without a topic (noise axes).
COMMON = ["the", "a", "of", "to", "and", "is", "for", "on", "in", "with", "le", "la", "les",
          "de", "du", "des", "un", "une", "et", "est", "pour", "sur", "nouvelle", "new", "hello",
          "bonjour", "please", "merci", "thanks", "our", "notre", "about", "this", "ce"]
CHARS = list("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789éèêàâôûùçîïÉ") + [
    "!", "\"", "#", "$", "%", "&", "'", "(", ")", "*", "+", ",", "-", ".", "/", ":", ";", "<",
    "=", ">", "?", "@", "[", "\\", "]", "^", "_", "`", "{", "|", "}", "~"]

# Normalizers of the real tokenizer, without the precompiled charsmap.
PUNCTUATION = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"


def normalizers(charsmap=None):
    inner = []
    if charsmap is not None:
        inner.append({"type": "Precompiled", "precompiled_charsmap": charsmap})
    inner.append({"type": "Replace", "pattern": {"Regex": " {2,}"}, "content": " "})
    seq = [{"type": "Sequence", "normalizers": inner}]
    for c in PUNCTUATION:
        seq.append({"type": "Replace", "pattern": {"String": c}, "content": " " + c + " "})
    seq.append({"type": "Replace", "pattern": {"Regex": "\\s+"}, "content": " "})
    seq.append({"type": "Strip", "strip_left": True, "strip_right": True})
    return {"type": "Sequence", "normalizers": seq}


def tokenizer_json(vocab, charsmap=None):
    return {
        "version": "1.0",
        "truncation": None,
        "padding": None,
        "added_tokens": [
            {"id": 0, "content": "[PAD]", "single_word": False, "lstrip": False,
             "rstrip": False, "normalized": False, "special": True},
            {"id": 1, "content": "[UNK]", "single_word": False, "lstrip": False,
             "rstrip": False, "normalized": False, "special": True},
        ],
        "normalizer": normalizers(charsmap),
        "pre_tokenizer": {"type": "Metaspace", "replacement": META,
                          "prepend_scheme": "always", "split": False},
        "post_processor": {"type": "TemplateProcessing",
                           "single": [{"Sequence": {"id": "A", "type_id": 0}}],
                           "pair": [{"Sequence": {"id": "A", "type_id": 0}},
                                    {"Sequence": {"id": "B", "type_id": 0}}],
                           "special_tokens": {}},
        "decoder": {"type": "Metaspace", "replacement": META, "prepend_scheme": "always",
                    "split": True},
        "model": {"type": "Unigram", "unk_id": 1, "vocab": vocab, "byte_fallback": False},
    }


def write_json(path, value):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(value, f, ensure_ascii=False, indent=None, separators=(",", ":"))
        f.write("\n")


class Lcg:
    """Small deterministic generator (no dependency on the random module's algorithm)."""

    def __init__(self, seed):
        self.state = seed

    def next(self):
        self.state = (self.state * 6364136223846793005 + 1442695040888963407) % (1 << 64)
        return self.state >> 33

    def small(self, bound):
        return int(self.next() % (2 * bound + 1)) - bound


def safetensors(rows, scales):
    n = len(rows)
    emb = bytes(struct.pack("b", v)[0] for row in rows for v in row)
    weights = b"".join(struct.pack("<f", s) for s in scales)
    header = {
        "__metadata__": {"format": "pt"},
        "embeddings": {"dtype": "I8", "shape": [n, DIM], "data_offsets": [0, len(emb)]},
        "weights": {"dtype": "F32", "shape": [n],
                    "data_offsets": [len(emb), len(emb) + len(weights)]},
    }
    text = json.dumps(header, separators=(",", ":")).encode("utf-8")
    text += b" " * ((8 - len(text) % 8) % 8)
    return struct.pack("<Q", len(text)) + text + emb + weights


def fake_model():
    rng = Lcg(20261203)
    vocab = [["[PAD]", 0.0], ["[UNK]", 0.0], [META, -6.0]]
    rows = [[0] * DIM, [0] * DIM, [0, 0, 0, 0, 2, 2, 2, 2]]
    for axis, words in TOPICS.items():
        for word in words:
            for form in (word, word[0].upper() + word[1:]):
                vocab.append([META + form, -3.0])
                row = [rng.small(4) for _ in range(DIM)]
                row[axis] = 120
                rows.append(row)
    for word in COMMON:
        vocab.append([META + word, -3.5])
        row = [rng.small(2) for _ in range(DIM)]
        row[4 + rng.next() % 4] = 20
        rows.append(row)
    for c in CHARS:
        for piece in (c, META + c):
            vocab.append([piece, -9.0])
            row = [0] * DIM
            row[4 + rng.next() % 4] = 3 + rng.next() % 4
            rows.append(row)
    scales = [0.01 + 0.001 * (i % 7) for i in range(len(rows))]
    out = os.path.join(HERE, "fake")
    os.makedirs(out, exist_ok=True)
    write_json(os.path.join(out, "tokenizer.json"), tokenizer_json(vocab))
    with open(os.path.join(out, "model.safetensors"), "wb") as f:
        f.write(safetensors(rows, scales))


MINI_TEXTS = [
    "",
    "   ",
    "Hello world",
    "The invoice for March is attached, please pay it before the end of the month.",
    "La facture de mars est jointe : merci de la régler avant la fin du mois !",
    "Réunion de lancement du projet, mardi à 10h30 (salle B-204).",
    "Rust 1.80 is out: LazyCell, LazyLock and exclusive ranges in patterns",
    "Votre vol AF1234 Paris-CDG → New York-JFK est annulé.",
    "été café naïve",
    "ﬁnance ① ＡＢＣ 　full width",
    "zero​width no break narrow",
    "control\x01chars\x1f and\ttabs\nnewlines\r\n",
    "東京で会議があります。北京欢迎你",
    "مرحبا بالعالم",
    "Καλημέρα κόσμε",
    "Привет, мир",
    "emoji \U0001F468‍\U0001F469‍\U0001F467 flags \U0001F1EB\U0001F1F7",
    "mail@example.com https://example.org/path?q=1&r=2#frag",
    "A" * 300,
    "multiple     spaces and others",
    "™ ℃ ½ ﬃ ㎏ Ⅻ",
    "[PAD] [UNK] <s> </s>",
    "Ünïcödé ÀÉÎÕÜ ß œ æ ø",
    "1234567890 3.14159 1,000,000 50%",
]


def mini_tokenizer(path):
    with open(path, encoding="utf-8") as f:
        full = json.load(f)
    charsmap = None
    for outer in full["normalizer"]["normalizers"]:
        for inner in outer.get("normalizers", []):
            if inner.get("type") == "Precompiled":
                charsmap = inner["precompiled_charsmap"]
    if charsmap is None:
        raise SystemExit("no precompiled charsmap in " + path)
    pieces = full["model"]["vocab"][2:]
    best = sorted(range(len(pieces)), key=lambda i: (-pieces[i][1], i))[:3000]
    vocab = [["[PAD]", full["model"]["vocab"][0][1]], ["[UNK]", full["model"]["vocab"][1][1]]]
    vocab += [pieces[i] for i in sorted(best)]
    expected = tokenizer_json(vocab, charsmap)
    if expected["normalizer"] != full["normalizer"]:
        raise SystemExit("the normalizers of the full tokenizer changed: update this script")
    write_json(os.path.join(HERE, "tokenizer-mini.json"), expected)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--full-tokenizer")
    args = parser.parse_args()
    fake_model()
    write_json(os.path.join(HERE, "mini-texts.json"), MINI_TEXTS)
    if args.full_tokenizer:
        mini_tokenizer(args.full_tokenizer)


if __name__ == "__main__":
    main()
