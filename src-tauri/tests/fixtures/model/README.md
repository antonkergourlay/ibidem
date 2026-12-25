# Local model fixtures (meaning search)

Test files of `src-tauri/src/model/`. The test suite never downloads anything: it uses these
files only. They are generated deterministically, never edited by hand.

| File | What it is |
|---|---|
| `fake/tokenizer.json`, `fake/model.safetensors` | Tiny static model of dimension 8 (int8 rows, one scale per row). Topic words of finance, meetings, software and travel share one axis each, in English and in French, so that the expected neighbours are obvious. |
| `tokenizer-mini.json` | The real normalizers of potion-multilingual-128M (precompiled charsmap included) with a Unigram vocabulary reduced to `[PAD]`, `[UNK]` and the 3,000 pieces with the best scores. |
| `mini-texts.json` | Texts covering the tokenizer edge cases (empty and blank strings, NFKC characters, combining accents, CJK, Arabic, Greek, Cyrillic, emoji sequences, zero-width and no-break spaces, control characters, long words). |
| `expected-ids.json`, `expected-ids-fake.json`, `expected-ids-full.json` | Token ids of `mini-texts.json` with the mini tokenizer, the fake model and the full pinned tokenizer, produced by the `tokenizers` crate 0.23.2. |

Regenerate the model files and the texts (Python standard library only):

```sh
python3 -I src-tauri/tests/fixtures/model/generate.py --full-tokenizer <path to the pinned tokenizer.json>
```

Without `--full-tokenizer`, `tokenizer-mini.json` is kept as it is. The pinned `tokenizer.json`
(SHA-256 `19f1909063da3cfe3bd83a782381f040dccea475f4816de11116444a73e1b6a1`) comes from
`https://huggingface.co/minishlab/potion-multilingual-128M/resolve/73908c3438cf03b6a01bcb9611d62b23d0726f08/tokenizer.json`.

The expected ids come from `expected_ids.rs`, a small program that is not part of the app. Build
it in a scratch crate outside the repository (or under the ignored `.tmp/` folder) whose
`Cargo.toml` names `expected_ids.rs` as its binary and depends on
`tokenizers = { version = "=0.23.2", default-features = false, features = ["fancy-regex"] }` and
`serde_json = "1"`, then run it once per tokenizer:

```sh
expected_ids tokenizer-mini.json mini-texts.json expected-ids.json
expected_ids fake/tokenizer.json mini-texts.json expected-ids-fake.json
expected_ids <pinned tokenizer.json> mini-texts.json expected-ids-full.json
```

The test that compares the compact tokenizer with `expected-ids-full.json` is ignored by
default; it runs when `MBOX_VIEWER_MODEL_DIR` names a folder holding the installed model files.
