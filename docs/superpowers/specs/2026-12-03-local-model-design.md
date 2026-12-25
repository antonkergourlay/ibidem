# Mbox Viewer: optional local model for AI search (search by meaning)

Date: 2026-12-03. Status: implemented on the branch
`feature/local-model` and released in 0.9.0. No em dash in this
document. Complements the main spec (`2026-12-01-mbox-viewer-design.md`), the annotations spec and
the MCP spec.

## 1. Goal and constraints

The user can install, once and only on request, a small multilingual embedding model. With it the
app finds messages about a topic even when they do not contain the words of the query, across French
and English ("AI search", which searches by meaning), and the similar messages of the reading
pane get better.

- Without the model, the app behaves exactly as v0.8: same commands, same results, same memory.
- The only network access the app ever makes is the model download that the user starts. Nothing
  is fetched at startup, there is no update check and no telemetry.
- The runtime is pure Rust where possible, with no dynamic library to ship. It builds for macOS
  universal, for Windows through `cargo-xwin` and for Linux in CI.
- A mailbox can hold 500,000 messages, so CPU throughput and memory are first-class criteria.

## 2. Decision

**Model:** `minishlab/potion-multilingual-128M` (Model2Vec static embeddings, 101 languages,
256 dimensions, MIT), as the int8 copy published in `soubruno/potion-multilingual-128M-int8`
(per-row symmetric int8, per-row scale stored in the `weights` tensor). **Runtime:** a loader
written in the app (about 400 lines): a strict safetensors reader, a compact Unigram tokenizer that
reproduces the `tokenizers` crate exactly, weighted mean pooling and L2 normalisation. No ML
framework, no ONNX Runtime, no `tokenizers` crate at run time. **Download:** 148,708,079 bytes,
shown as **149 MB**.

| Criterion | potion-multilingual-128M int8 (chosen) | granite-embedding-97m-multilingual-r2 (candle) | multilingual-e5-small (candle) |
|---|---|---|---|
| Kind | static embeddings (token table, mean pooling) | ModernBERT transformer, 12 layers, CLS pooling | BERT transformer, 12 layers, mean pooling |
| Licence | MIT | Apache-2.0 | MIT |
| Download (exact bytes) | 148,708,079 (149 MB) | 220,192,456 (220 MB, bf16) | 487,724,985 (488 MB, f32; no smaller safetensors upstream) |
| Throughput, 1 thread (msg/s) | 20,463 | 17.9 | 17.0 |
| Throughput, 8 threads (msg/s) | 120,158 | 53.7 to 58.2 | 56.9 |
| Time for 500,000 messages, 8 threads (model only) | about 4 s | about 2.5 h | about 2.4 h |
| RSS after load | 192 MB (heap), 73 MB (mmap) | 602 MB (f32 weights) | 487 MB |
| Peak RSS | 316 MB (load) | 983 MB | 1,285 MB |
| Cross-lingual sanity set, top 1 | 39 / 40 (MRR 0.988) | 40 / 40 | 40 / 40 |
| Topic queries on the fixture, top 1 / top 3 | 10 / 12, 11 / 12 | 11 / 12, 12 / 12 | 10 / 12, 12 / 12 |
| Runtime crates | own loader + `tantivy-fst` (in tree), `spm_precompiled` | candle 0.11 (gemm, half, float8, zip 9...) + `tokenizers` | same as granite |
| Pure Rust, no dynamic library | yes | yes | yes |

The transformers are slightly better on the hardest queries but 2,000 times slower: embedding a
500,000-message mailbox would keep every core busy for more than two hours, and they need 3 to 6
times the memory. ONNX Runtime (fastembed, `ort`) would make them about 3 to 5 times faster with
the 118 MB int8 ONNX files, but it needs a native library per platform, which the constraints
exclude; it was not measured. The static model embeds a whole mailbox in seconds (the real job is
bounded by reading the stored text from the index), fits in 200 MB while in use and in 0 MB when
unused, and its cross-lingual quality is good on mail-like text. Hybrid ranking with BM25 (section
9) covers its known weaknesses (word order, negation, rare proper nouns).

Granite r2 stays the candidate for a later "high quality" option if the owner wants one (opt-in,
220 MB, hours of background work on big mailboxes); nothing in this design prevents a second model
id.

## 3. Measurements

Machine: Apple M1 Pro, 8 cores (6 performance, 2 efficiency), 16 GB, macOS. Release builds
(`opt-level = 3`), Rust 1.100. Scratch crate under `.tmp/scout/` (deleted after the measurements).

- **Throughput:** 10,000 deterministic synthetic texts of exactly 300 characters (mail-like French
  and English sentences with reference numbers, 68.9 tokens on average). Model2Vec: one text per
  call, `rayon` pool of 1 or 8 threads. Transformers: batches of 16 (and 32) padded texts, candle
  CPU f32, its own threading (`RAYON_NUM_THREADS=1` for the single-thread figure), 1,000 texts
  (200 for the single-thread figure).
- **Memory:** RSS from `ps`, peak from `getrusage`.
- **Cross-lingual sanity set:** 20 English and French translation pairs of mail sentences
  (invoice, flight cancelled, meeting moved, password expiry, salary not paid...) and 10 hard
  distractors per language that share words with a pair but mean something else ("The invoice
  template needs a new logo"). Each sentence of one language ranks the 30 sentences of the other;
  40 trials. Potion's only miss: "The invoice for March is attached, please pay it before the end
  of the month" ranks its translation second, after "Le modèle de facture a besoin d'un nouveau
  logo".
- **Topic queries:** the 30 messages of `src-tauri/tests/fixtures/gmail-takeout-sample.mbox`
  (subject plus the first 2,000 characters of the text body), 12 queries, 8 of them in French over
  English mail ("réunion de lancement du projet", "hébergement des données en Europe", "le programme
  plante quand le fichier est vide"...). Potion misses "le programme plante quand le fichier est
  vide" (a paraphrase without any shared concept word) and ranks "Rust 1.80 is out" third for
  "nouvelle version du langage de programmation".
- **Model2Vec variants measured:** with the `tokenizers` 0.23.2 crate the RSS after load is 772 MB
  (its Unigram trie is one hash map per node: about 700 MB for 500,353 pieces) and the throughput
  10,446 / 53,845 msg/s. The compact tokenizer of section 5 brings the RSS to 192 MB and doubles the
  throughput, with **identical token ids on 10,169 texts** (the 10,000 synthetic texts, the sanity
  set, every message of the Gmail sample and of the charset fixtures, and edge cases: empty and
  blank strings, NFKC-sensitive characters, CJK, Arabic, Greek, Cyrillic, ZWJ emoji and flags,
  combining accents, zero-width and no-break spaces, control characters, 5,000-character words,
  10,000-character texts).
- **int8 copy fidelity:** 18 rows of the official f32 file (fetched with HTTP range requests,
  rows 0 to 500,352) against the int8 copy: cosine between the official row and the dequantised
  row at least 0.99991, scales identical, and the documented recipe (`scale = max|x| / 127`,
  `q = round(x / scale)` clamped to [-127, 127]) reproduces all 4,608 sampled int8 values exactly.
- **Brute-force scoring:** dot products of one int8 query against 500,000 int8 vectors of 256
  dimensions take 4.0 ms on 1 thread and 1.2 ms on 8 threads. No approximate index is needed.
- **Cross-compilation:** a crate with the runtime dependencies of this design (`tantivy-fst`,
  `spm_precompiled`, `unicode-segmentation`, `regex`, `serde_json`, `sha2`, `ureq` with `rustls`
  and `ring`) passes `cargo check` on macOS and `cargo xwin check --target x86_64-pc-windows-msvc`.
  A real download through `ureq` + `rustls` followed the Hugging Face redirect and fetched the
  18,616,131-byte tokenizer in 1.0 s.

## 4. Model files

Pinned in the binary (`semantic::model::FILES`): URL at a commit hash, SHA-256 and size. The app
downloads exactly these two files; the values of `config.json` are compile-time constants
(256 dimensions, `normalize: true`, unknown token `[UNK]` id 1, 500,353 rows, at most 512 tokens).

| File | URL | Bytes | SHA-256 |
|---|---|---:|---|
| `model.safetensors` | `https://huggingface.co/soubruno/potion-multilingual-128M-int8/resolve/416a7ac28500ceeefc6d84e5d556532fe5ed2d30/model.safetensors` | 130,091,948 | `e72b6c07955e754abc6823e356c55523d0c50832a665df4eff27951840150462` |
| `tokenizer.json` | `https://huggingface.co/minishlab/potion-multilingual-128M/resolve/73908c3438cf03b6a01bcb9611d62b23d0726f08/tokenizer.json` | 18,616,131 | `19f1909063da3cfe3bd83a782381f040dccea475f4816de11116444a73e1b6a1` |
| Total | | **148,708,079** | |

- `model.safetensors` header (160 bytes): `embeddings` I8 `[500353, 256]` at `[0, 128090368]`,
  `weights` F32 `[500353]` at `[128090368, 130091780]`. The tokenizer comes from the official
  repository (byte-identical in the copy).
- **Fallback source**, used only when the copy answers 404 or 410: the official f32 table
  `https://huggingface.co/minishlab/potion-multilingual-128M/resolve/73908c3438cf03b6a01bcb9611d62b23d0726f08/model.safetensors`,
  512,361,560 bytes, SHA-256 `14b5eb39cb4ce5666da8ad1f3dc6be4346e9b2d601c073302fa0a31bf7943397`
  (header 80 bytes: `embeddings` F32 `[500353, 256]`). The installer verifies it, then quantises it
  locally with the same recipe into the same int8 layout and deletes the f32 file. Because the
  download is then 530,977,691 bytes (531 MB), the app asks the user to confirm this new size
  before starting it.
- Model id stored with the vectors: `potion-multilingual-128M@73908c34/int8-row`. Credits shown in
  Settings: "potion-multilingual-128M by The Minish Lab, MIT licence; vocabulary from BAAI/bge-m3".
- Rejected sources: the official f32 file as the main source (531 MB), `natzx94/...-int8` (same
  recipe, different bytes, not row-checked), the vocabulary-quantised and nf4 copies (64 to 68 MB,
  lower fidelity), `alikia2x/...-int8-strip` (zip, Apache relicensing).

## 5. Runtime (`src-tauri/src/semantic/`)

### 5.1 Loader (`model.rs`)

- Reads both files into memory (no mmap, same rule as the mbox reader: a file changed under a
  mapping is undefined behaviour). Each file is checked for its pinned size before parsing.
- Safetensors: header length u64 LE at most 64 KiB, JSON object with exactly `embeddings` (I8,
  shape `[500353, 256]`) and `weights` (F32, shape `[500353]`), optional `__metadata__`, offsets
  contiguous and inside the file, data length equal to `rows * dim` and `rows * 4`. Anything else
  is `model_unreadable`. The validation is a function of the parsed header and the expected
  constants, so tests can use a tiny fixture with other shapes.
- The table stays int8 in memory (128 MB) with the per-row scales (2 MB).
- `encode(text) -> Option<[i8; 256] + scale>`: cut the text at 3,584 characters (512 tokens times
  the median piece length 7, as model2vec), tokenise, drop `[UNK]` ids, keep the first 512 ids,
  sum `q[id] * scale[id]` in f32, divide by the count, L2-normalise. No token: `None`. The result
  is quantised for storage: `s = max|v| / 127`, `q = round(v / s)`.
- Lifecycle: `AppState` holds `Option<Arc<SemanticModel>>`, loaded on the first need (an embedding
  job or a semantic query; 0.35 s on the M1 Pro) and dropped when no job runs and no semantic query
  happened for 5 minutes (one delayed task armed on each use, no polling). RAM at rest: 0 when the
  model is unused, about 200 MB while it is loaded. The MCP process and the command line load it
  per process on the first semantic call.

### 5.2 Compact Unigram tokenizer (`tokenizer.rs`)

Reproduces `tokenizers` 0.23.2 for the pinned `tokenizer.json` (and fails with `model_unreadable`
on any other construct):

1. Normalizer, applied in order from the JSON: `Sequence` (flattened), `Precompiled` (base64
   charsmap read with `spm_precompiled::Precompiled`; the text is walked by extended grapheme
   clusters: a cluster shorter than 6 bytes is transformed as a whole when the charsmap has it,
   otherwise char by char, exactly as `tokenizers::normalizers::precompiled`), `Replace` with a
   `String` pattern (`str::replace`) or a `Regex` pattern (`regex` crate, size limit 1 MiB),
   `Strip`.
2. An empty normalised string gives no token. Otherwise `Metaspace` (`prepend_scheme: always`,
   `split: false`): spaces become `▁` and a `▁` is prepended when the string does not start with
   one.
3. Vocabulary: the 500,353 pieces in a `tantivy_fst::Map` (5.3 MB; the value is the id; on a
   duplicate piece the last id wins, like the `token_to_ids` map of `tokenizers`) and the scores in
   a `Vec<f64>`.
4. Viterbi exactly as `Unigram::encode_optimized`: for each char boundary, walk the FST byte by byte
   from that position (common prefix search) and relax `best[end]` with `score + best[start]`
   (strictly greater wins, first writer wins ties); when no piece covers exactly the next char, add
   an unknown edge of score `min_score - 10`. Backtrack; consecutive unknown pieces fuse into one
   `[UNK]` id. Added tokens (`[PAD]`, `[UNK]`) are not split out of the input text; they never
   survive the punctuation `Replace` rules of this tokenizer anyway.

Tests: unit tests on a fixture `src-tauri/tests/fixtures/semantic/tokenizer-mini.json` (the real
charsmap and normalizers, the 3,000 most frequent pieces plus `[PAD]` and `[UNK]`) against expected
ids produced once by the `tokenizers` crate (generator script next to the fixture, like
`generate.py`), and an `#[ignore]` test that compares against the full model when
`MBOX_VIEWER_MODEL_DIR` is set.

### 5.3 Text that is embedded (recipe version 1)

`subject + "\n" + body`, where `body` is the stored body (`body_stored`) with quoted lines (first
non-space character `>`) removed and everything after a signature line (`-- `) removed, cut at 2,000
characters. Attachment text is not embedded in version 1. A message whose recipe gives no token is
recorded as empty and never matches. The recipe version is part of the store header: changing the
recipe re-embeds every mailbox.

### 5.4 Crates

| Crate | Status | Use |
|---|---|---|
| `tantivy-fst = "=0.5.0"` | already in the tree (tantivy) | vocabulary FST |
| `regex`, `serde_json`, `unicode-segmentation`, `sha2 0.11`, `base64 0.22`, `rayon` | already in the tree | normaliser regexes, JSON, graphemes, checksums, charsmap, parallel jobs |
| `spm_precompiled = "=0.1.4"` | new (Apache-2.0, pure Rust; brings `base64 0.13`, `nom 7` already in the tree) | precompiled charsmap |
| `ureq = { version = "=3.5.2", default-features = false, features = ["rustls"] }` | new (MIT or Apache-2.0); brings `ureq-proto`, `utf8-zero`, `rustls 0.23`, `rustls-pki-types`, `rustls-webpki`, `ring 0.17` (C and assembly, cross-compiles with `cargo-xwin`), `untrusted`, `webpki-roots`, `zeroize` | the download only |

`tokenizers`, `candle`, `ort` and `model2vec-rs` are not used. `model2vec-rs` 0.5.1 would bring
`tokenizers` 0.21 (the 700 MB trie) and `anyhow`.

## 6. Embedding store

One sidecar per mailbox: `app_local_data_dir/indexes/<mailbox_id>/vectors.bin`, inside the index
directory, so that `remove_mailbox` and `cleanup_orphan_indexes` delete it with the index.

- **Header**, 4,096 bytes: magic `MBXVEC01` (8 bytes), `u32` LE JSON length, then the JSON
  `{ "format": 1, "model_id": "potion-multilingual-128M@73908c34/int8-row", "dim": 256,
  "dtype": "i8", "recipe": 1, "index_generation": "<hex>" }`, zero padded. `index_generation` is a
  hash of `mailbox-meta.json` (source signature, message count, index format, indexing date).
- **Records** from offset 4,096, fixed size 280 bytes, append-only: `id: u64`, `fingerprint: u64`
  (first 8 bytes of the BLAKE3 hash of the recipe text), `scale: f32`, `flags: u32` (bit 0 = empty
  text), `vector: [i8; 256]`. A later record for the same id replaces an earlier one. A trailing
  partial record (crash) is ignored and truncated on the next write. When more than 25 percent of
  the records are superseded, the job rewrites the file through a temporary file and a rename.
- **Size:** 28 MB per 100,000 messages (140 MB for 500,000).
- **Validity:** a header whose `model_id`, `dim`, `dtype` or `recipe` differs from the running
  app means "no vectors" (the job rebuilds the file). A different `index_generation` keeps the
  records but the job checks each one against the fingerprint of the current text before trusting
  it. Until then, the readers (meaning search, similar messages, MCP server, command line) ignore
  the records: the header keeps the previous generation until a job has walked the whole index,
  and the records it could not check are dropped before the new generation is written. Ids are stable for an unchanged file and for the unchanged prefix of an mbox that grew, so a
  reindex re-embeds only what changed.
- **Reindex swap:** `reindex_mailbox` builds a new index directory; the swap moves `vectors.bin`
  from the old directory into the new one before the old one is deleted.
- **Search reads** stream the file in 8 MiB chunks (memory bound: one buffer plus a top-K heap) and
  rely on the OS page cache; ids and vectors are not kept resident. 140 MB read from the page cache
  plus 1.2 ms of scoring keeps a 500,000-message semantic query well under 100 ms; the fused result
  list of a query is cached per mailbox for pagination (last 4 queries).

## 7. Background embedding job

- **When the model is installed while a mailbox is indexed**, the indexer embeds each message in
  its pipeline (the text is already in hand; at 120,000 texts per second on 8 threads the cost is
  a few percent of indexing time) and
  writes `vectors.bin` with the index, so a new mailbox is ready for meaning search when its index
  is.
- **Otherwise** (model installed after the mailbox was indexed, recipe or model change, a reindex
  that changed the generation), an embedding job reads the stored fields of the index in id order,
  skips ids already valid, embeds the rest on a `rayon` pool of `max(1, cores / 2)` threads, and
  appends records in batches of 4,096 with a flush after each batch. A job is resumable: an
  interrupted job continues from the missing ids at the next start.
- **Scheduling:** one embedding job at a time, after the indexing queue (it waits while two
  indexing jobs run), active mailbox first, then the others in registry order. Jobs start after
  `install_model` succeeds, when a mailbox becomes `ready` without complete vectors, and at
  startup for mailboxes with incomplete vectors.
- **Progress:** event `embedding-progress` `{ mailbox_id, phase, done, total }` with `phase` in
  `queued`, `embedding`, `done`, `cancelled`, `failed`, at most 4 times per second, and
  `MailboxInfo.semantic` (section 11) refreshed with `mailbox-updated` at each phase change.
- **Cancellation:** `cancel_embedding(mailbox_id)`, and automatically on `remove_mailbox`,
  `reindex_mailbox` (the job restarts after the swap), `uninstall_model` and application exit
  (`AtomicBool` checked between batches).
- **Failures:** an unreadable stored document is skipped and counted (`failed` count in
  `SemanticInfo`); a full disk stops the job with reason `not_enough_disk_space`; never a panic
  (`catch_unwind` around the encode of each batch like the MIME parser).

## 8. Installation

- `install_model()` starts a background task and returns `ModelStatus` (`downloading`).
  1. Free space check on the app data volume: the download size plus 5 percent, plus the space
     reserved by running extractions (same accounting as v0.8). Failure: `model_not_enough_disk_space`.
  2. Staging folder `app_local_data_dir/model/.staging/` (created with mode 0700 on Unix). Each file
     is fetched with `ureq` over HTTPS only (`https_only(true)`), at most 5 redirects, every
     redirect target must be `https://huggingface.co/...` or a host ending in `.hf.co` (today
     `us.aws.cdn.hf.co`), connect timeout 30 s, read timeout 60 s, proxy from the standard
     environment variables, `User-Agent: Mbox-Viewer/<version>`, no cookie, no authentication
     header, no query parameter added.
  3. The body is streamed to `<file>.part` with a running SHA-256; more bytes than the pinned size
     aborts at once. A `.part` file left by an interrupted install is resumed with `Range:
     bytes=<len>-` after hashing what is already there; a server that ignores the range restarts
     the file from zero.
  4. Size and SHA-256 must equal the pinned values. Otherwise the staging folder is deleted and the
     error is `model_checksum_mismatch` with the file name.
  5. The files are synced to disk, `manifest.json` is written last (`model_id`, files with sizes
     and checksums, `installed_at`, app version), and the staging folder is renamed to
     `app_local_data_dir/model/potion-multilingual-128M-int8/` (a previous folder with that name is
     removed first). The model is then loaded and encodes a test sentence before the status becomes
     `installed`.
- Progress: event `model-status` with `ModelStatus` (`bytes_done` / `download_bytes`) at most
  10 times per second, then at each state change. `cancel_model_install()` stops the download and
  keeps the `.part` files for a later resume. `uninstall_model()` cancels the embedding jobs, drops
  the model, deletes `model/` and every `vectors.bin`. `reinstall_model()` (the settings button
  "Download again") deletes `model/` only and runs `install_model()`; the vectors stay valid
  because the model id is the same.
- At startup the app reads `manifest.json` and checks the two file sizes (no hashing). The full
  SHA-256 is checked again when the model is loaded for the first time in a process (0.3 s); a
  mismatch gives the status `failed` with `model_unreadable` and a "Download again" button.

## 9. Search behaviour

### 9.1 Modes

`SearchMode` = `keyword` (default, v0.8 behaviour), `semantic`, `hybrid`. The query is parsed as
today. The **text of meaning** is the positive free-text words and phrases (`TextField::Any`, not
under a negation), joined with spaces. The **filter** is the query with those words removed:
operators (`from:`, `label:`, `after:`, `has:attachment`, `tag:`, `folder:`...), negations and
words under a field operator keep filtering in every mode.

- `semantic`: candidates = messages that match the filter (all messages when the filter is empty)
  and have a non-empty vector; score = cosine with the embedded text of meaning; results below
  `SEMANTIC_MIN_COSINE` (0.20, calibrated with the fixture tests) are dropped; at most
  `SEMANTIC_MAX_RESULTS` (1,000). Sort `relevance` = cosine; `date_desc` / `date_asc` sort these
  results by date.
- `hybrid`: list A = the keyword search of the full query (BM25, relevance order, first 1,000);
  list B = the `semantic` list (first 1,000). Fused by reciprocal rank fusion:
  `score(d) = sum over lists of 1 / (60 + rank(d))`, ranks from 1, ties broken by date descending.
  `total` = size of the union. Exact keyword matches therefore stay near the top, and messages
  found only by meaning follow.
- No text of meaning (the query is only operators, or empty): `semantic` and `hybrid` run as
  `keyword` and add the warning `semantic_query_empty`.
- Vectors missing for part of the mailbox: results cover the embedded messages (plus every keyword
  match in `hybrid`) and the warning `semantic_index_incomplete` (`done`, `total`) is added.
- Model not installed: `semantic` and `hybrid` fail with `model_not_installed`.
- `MessageSummary.semantic_match: bool` (optional in TypeScript, `false` elsewhere): `true` when
  the message is in the results only through its vector (not in list A). Snippets: list A items
  keep their highlighted snippet; vector-only items get `snippet: null` and show `preview`.

### 9.2 User interface

- **Search bar:** a button "AI search" / "Recherche IA" (icon plus label), always shown when the backend
  reports a model status (hidden when `modelStatus` is null). Model installed: a toggle
  (`aria-pressed`). Model not installed or install failed: an "off, available" style (dashed
  outline, no `aria-pressed`, `aria-haspopup="dialog"`), tooltip "AI search: install the local
  model (149 MB, once)" / « Recherche IA : installer le modèle local (149 Mo, une fois) »;
  a click opens the dialog of section 10.1. Install running: a thin progress line under the label,
  tooltip "AI search: installing the local model (42%)" / « Recherche IA : installation
  du modèle local (42 %) », a click opens the same dialog with the progress and Cancel. On, the
  app searches in `hybrid` mode and the sort switches to
  relevance (the user can still pick a date sort); off, the sort in use before comes back, and the
  forced relevance is never saved in the prefs. The state lasts for the session
  (`sessionStorage`): each start searches by keywords, as v0.8. Tooltip: "Also find messages about the same topic, in French or English".
- Results found only by meaning carry a small badge "By meaning" / "Par le sens" (`semantic_match`).
- While the active mailbox is being prepared, the warning chip reads "AI search covers 12,000
  of 50,000 messages for now" and updates with `embedding-progress`.
- **Similar messages** (reading pane, `search_similar`): when the message has a vector, list A =
  the current `MoreLikeThisQuery` (first 150) and list B = the cosine neighbours (first 150), both
  with the current exclusions (the message, its thread, copies with the same Message-ID), fused by
  RRF. Without a vector (or without the model), v0.8 behaviour.
- **Multi-mailbox search** (`search_many`, used by the MCP tool `search_all_mailboxes` and by
  `--search-all`; the app has no multi-mailbox command): cosine scores
  are comparable across mailboxes (same model), so list B is the global cosine ranking and list A
  the global relevance ranking of v0.6; fusion as above; window capped at 10,000 as today.

## 10. Startup prompt, settings and copy

### 10.1 Startup prompt

Shown at most once per start, when all of these hold: at least one mailbox is there, the model is
not installed and no install is running, `Settings.semantic.prompt` is `ask`, `snoozed_until` is
null or in the past, and no other dialog is open. It is evaluated after the first `list_mailboxes`
(a registered mailbox is enough) and again each time a mailbox becomes ready (`mailbox-updated`),
so a new user who starts on the Welcome screen gets it once the first mailbox is open and indexed.
The AI search button of the search bar opens the same dialog at any time while the model is not
installed (section 9.2). It is a modal dialog with three buttons.
**Install** calls `install_model`; the dialog then shows the progress with **Cancel** and closes
when the model is installed (it can be closed earlier, the download goes on). **Not now** sets
`snoozed_until` to now plus 7 days. **Never** sets `prompt` to `never`.
The size comes from `ModelStatus.download_bytes`, formatted in decimal units with no decimal
(148,708,079 bytes gives "149 MB"; 1 MB = 1,000,000 bytes, as in `docs/messages.md`).

English (`model.prompt.*`):

- Title: "Enable AI search with a local model?"
- Body 1: "Mbox Viewer can then find messages about a topic even when they do not contain the words
  you type, in French and in English, and suggest better similar messages."
- Body 2: "This needs a one-time download of {size}. The model is stored in the app data folder on
  this computer, and you can remove it at any time in Settings."
- Body 3: "After this download, the model works offline. Apart from the images you choose to show,
  Mbox Viewer makes no other connection on its own." (Show images and Always show images load
  remote content: the sentence must not claim more.)
- MCP note, after Body 3 (`data-testid="model-prompt-mcp"`, key `model.prompt.mcp`): "To let an
  external AI agent read your mail instead (Claude Desktop, Claude Code or another MCP client),
  enable the MCP server in {settings}. What that agent reads is sent to its model provider
  (Anthropic for Claude, or another), unlike AI search, which stays on this computer." `{settings}`
  is a button labelled "Settings" (`model.prompt.mcpSettings`, `data-testid="model-mcp-settings"`)
  that closes the dialog and opens the Settings on the MCP section
  (`setSettingsOpen(true, "mcp")`: the section scrolls into view and its Enable checkbox gets the
  focus). The note stays visible while the download runs.
- Buttons: "Install", "Not now", "Never".
- Examples block, between Body 1 and Body 2 (`data-testid="model-prompt-examples"`), titled "You
  type / it also finds". Three rows, each with the query in a search-looking pill, then two or three
  message subjects that it finds although they do not contain the typed words, in the other
  language where relevant:
  - "March invoice" finds "Facture de mars", "Invoice for March services" and "Your payment of
    03/2026".
  - "wifi connection problem" finds "Le routeur ne répond plus", "Can't connect to the network" and
    "Box en panne depuis hier".
  - "dentist appointment" finds "Rappel : consultation du 12 mai" and "Dental appointment
    confirmation".
  Under the rows: "Exact words still come first: an order number or an address is found as
  before." Above the block, a decorative inline SVG of about 300 by 90 pixels (`aria-hidden`, drawn
  with `currentColor` and the CSS variables of the theme, no gradient) shows a search pill on the
  left linked by lines to three message cards on the right, with the subjects of the first example.
  The block stays visible while the download runs, and it may scroll inside the dialog at the
  minimum window size.

French (`model.prompt.*`):

- Titre : « Activer la recherche IA avec un modèle local ? »
- Texte 1 : « Mbox Viewer pourra alors retrouver les messages qui parlent d'un sujet même s'ils ne
  contiennent pas les mots que vous tapez, en français comme en anglais, et proposer des messages
  similaires plus pertinents. »
- Texte 2 : « Il faut pour cela un téléchargement unique de {size}. Le modèle est enregistré dans
  le dossier de données de l'application sur cet ordinateur, et vous pouvez le supprimer à tout
  moment dans les Paramètres. »
- Texte 3 : « Après ce téléchargement, le modèle fonctionne hors connexion. En dehors des images
  que vous choisissez d'afficher, Mbox Viewer n'établit aucune autre connexion de lui-même. »
- Note MCP : « Pour laisser un agent IA externe lire votre courrier (Claude Desktop, Claude Code ou
  un autre client MCP), activez le serveur MCP dans les {settings}. Ce que cet agent lit est
  transmis à son fournisseur de modèle (Anthropic pour Claude, ou un autre), contrairement à la
  recherche IA, qui reste sur cet ordinateur. » Le bouton {settings} s'intitule « Paramètres ».
- Boutons : « Installer », « Plus tard », « Jamais ».
- Exemples, entre le texte 1 et le texte 2, sous le titre « Vous tapez / il trouve aussi » :
  - « facture de mars » trouve « March invoice », « Invoice for March services » et « Votre
    règlement du 03/2026 ».
  - « problème de connexion wifi » trouve « Can't connect to the network », « Le routeur ne répond
    plus » et « Box en panne depuis hier ».
  - « rendez-vous chez le dentiste » trouve « Dental appointment confirmation » et « Rappel :
    consultation du 12 mai ».
  Sous les exemples : « Les mots exacts restent en tête : un numéro de commande ou une adresse se
  retrouvent comme avant. »

Fallback confirmation (`model.fallback.*`), when the copy of the model is no longer available:
"The usual copy of the model is no longer available. Mbox Viewer can download the original model
instead: {size}. It converts it on your computer to the same 149 MB model." / « La copie habituelle
du modèle n'est plus disponible. Mbox Viewer peut télécharger le modèle d'origine à la place :
{size}. Il le convertit sur votre ordinateur en un modèle identique de 149 Mo. » Buttons "Download"
/ "Cancel", « Télécharger » / « Annuler ».

### 10.2 Settings section "Local model" / « Modèle local »

New component `src/components/SemanticSection.tsx`, after the reading section and before the MCP
section of `SettingsDialog.tsx`.

- Status line, one of:
  - "Not installed. The download is 149 MB." / « Non installée. Le téléchargement fait 149 Mo. »
  - "Downloading: 61 MB of 149 MB." / « Téléchargement : 61 Mo sur 149 Mo. » with a progress bar
    and a **Cancel** button.
  - "Checking the downloaded files." / « Vérification des fichiers téléchargés. »
  - "Installed on 3 December 2026. The model uses 149 MB in the app data folder." / « Installée le
    3 décembre 2026. Le modèle occupe 149 Mo dans le dossier de données de l'application. »
  - "The installation failed: {error}" / « L'installation a échoué : {error} » (translated by code).
- Buttons: **Install** (not installed or failed), **Download again** (in place of Install when
  the model files cannot be read), **Remove the model** (installed; confirmation: "Remove the
  model and the prepared data of every mailbox? AI search stops until you install the model
  again, and the installation is no longer suggested at startup." / « Supprimer le modèle et les
  données préparées de toutes les boîtes ? La recherche IA s'arrête jusqu'à la prochaine
  installation, et l'installation n'est plus proposée au démarrage. »). Removing sets `prompt` to
  `never`.
- Preparation: "Prepared: 3 of 4 mailboxes. Inbox: 12,000 of 50,000 messages." / « Préparation :
  3 boîtes sur 4. Inbox : 12 000 messages sur 50 000. »
- Checkbox "Suggest the installation at startup" / « Proposer l'installation au démarrage »
  (`prompt` = `ask` when ticked).
- Credits line with the model name and licence (section 4).

## 11. Contracts (to add to `docs/contracts.md`, section "AI search (v0.9)")

### 11.1 Rust and TypeScript types

```ts
type SearchMode = "keyword" | "semantic" | "hybrid";

interface SemanticSettings {            // Settings.semantic, serde default
  prompt: "ask" | "never";              // default "ask"
  snoozed_until: number | null;         // Unix seconds
}

interface ModelStatus {
  state: "not_installed" | "downloading" | "verifying" | "installed" | "failed";
  model_id: string;                     // "potion-multilingual-128M@73908c34/int8-row"
  download_bytes: number;               // 148708079 (530977691 when the fallback is confirmed)
  bytes_done: number;
  installed_at: number | null;          // Unix seconds
  error: AppError | null;               // last failure, translated by code
  fallback_available: boolean;          // true after a 404 or 410 on the copy
}

interface SemanticInfo {                // MailboxInfo.semantic, null when the model is not installed
  state: "queued" | "running" | "ready" | "partial" | "cancelled" | "failed";
  done: number;                         // messages with a valid record (empty texts included)
  total: number;                        // message_count
  failed: number;
  reason: StatusReason | null;          // not_enough_disk_space, internal
}
```

`MessageSummary.semantic_match?: boolean` (section 9.1). `Settings` gains `semantic`.
`MailboxInfo` gains `semantic: SemanticInfo | null` (serde default null, optional in TypeScript).

### 11.2 Commands and events

| Command | Parameters | Returns | Notes |
|---|---|---|---|
| `search` | `mailboxId, query, offset, limit, sort?, mode?` | `SearchResponse` | `mode` defaults to `keyword`; additive parameter |
| `get_model_status` | (none) | `ModelStatus` | |
| `install_model` | `fallback?` (bool, default false) | `ModelStatus` | `model_install_running` if already running; `fallback: true` only after the user confirmed the fallback size |
| `cancel_model_install` | (none) | `ModelStatus` | idempotent |
| `reinstall_model` | (none) | `ModelStatus` | |
| `uninstall_model` | (none) | `ModelStatus` | cancels the embedding jobs, deletes `model/` and every `vectors.bin` |
| `cancel_embedding` | `mailboxId` | (none) | idempotent |

| Event | Payload | When |
|---|---|---|
| `model-status` | `ModelStatus` | at most 10 times per second during a download, then at each state change |
| `embedding-progress` | `{ mailbox_id, phase, done, total }` | at most 4 times per second per job |

### 11.3 Codes (`docs/messages.md`, `messages.rs`, `mockMessages.ts`, `i18n.ts` en and fr)

Errors, `AppError::Coded` of kind `other`:

| Situation | code | params | Message |
|---|---|---|---|
| `semantic` or `hybrid` search (app, MCP, command line) without the model | `model_not_installed` | | `The AI search model is not installed: install it in Settings` |
| `install_model` while an install runs | `model_install_running` | | `The AI search model is already being installed` |
| network or HTTP failure | `model_download_failed` | `error` | `The download of the AI search model failed: {error}` |
| size or SHA-256 differs from the pinned value | `model_checksum_mismatch` | `file` | `The downloaded file {file} is not the expected one: nothing was installed` |
| not enough space for the download | `model_not_enough_disk_space` | `needed`, `available` (bytes, plain digits) | `Not enough disk space to install the AI search model: {needed} needed, {available} available` |
| installed files missing, wrong size, wrong checksum or unparsable | `model_unreadable` | | `The AI search model cannot be read: download it again in Settings` |

Search warnings:

| Situation | code | params | Message |
|---|---|---|---|
| vectors missing for part of the mailbox | `semantic_index_incomplete` | `done`, `total` (plain digits) | `AI search covers {done} of {total} messages for now` |
| no free text to compare | `semantic_query_empty` | | `AI search needs words to compare: the query was searched by keywords only` |

## 12. MCP server and command line

- `search_messages` and `search_all_mailboxes` gain `mode?` (`keyword` default, `semantic`,
  `hybrid`). Items gain `semantic_match` (only when true). The tool descriptions say that
  `semantic` finds messages about a topic in any language and that operators still filter.
- Without the model, `mode` other than `keyword` is an `isError` result with the text
  `model_not_installed: The AI search model is not installed. Ask the user to install it in
  Mbox Viewer Settings, or search with mode keyword.` Warnings use the codes of section 11.3.
- `search_similar` keeps its parameters and uses the vectors when they exist (section 9.2).
- The MCP server and the command line never download, never embed mail and never write
  `vectors.bin`: they load the installed model read-only (lazily, dropped after 5 idle minutes in
  the MCP process), embed only the query, and read the sidecar. The audit log records `mode`.
- Command line: `--search` and `--search-all` gain `--mode keyword|semantic|hybrid` (default
  `keyword`). Model missing: stderr `mbox-viewer: model_not_installed: The AI search model is
  not installed: install it in Settings`, exit code 1 (same class as a mailbox that is not ready).
  Warnings go to stderr as today.

## 13. Security model

- **One network path.** The only HTTP client of the app (`ureq`) lives in
  `semantic/install.rs` and is reachable only from `install_model` and `reinstall_model`, which
  only the Settings button, the startup dialog and the fallback dialog call. A test asserts that
  no other module references `ureq`. The MCP server and the command line never download.
- **Pinned content.** URLs name commit hashes; sizes and SHA-256 are constants in the binary.
  Nothing downloaded is trusted before both match. TLS (`rustls`, Mozilla roots from
  `webpki-roots`) protects privacy; integrity rests on the checksums.
- **Bounded transfer.** HTTPS only, at most 5 redirects to an allowlist of hosts, a hard byte cap
  per file (the pinned size), timeouts, cancellable.
- **Atomic install.** Staging folder, verification, sync, manifest written last, one rename. A crash
  leaves either the previous state or a staging folder that the next install resumes or deletes. A
  half-installed model is never loaded.
- **No execution of downloaded content.** The files are data: a safetensors header parsed by our
  own bounded parser (no pickle, no code), a JSON tokenizer of which only the listed normaliser,
  pre-tokenizer and model types are accepted, regexes compiled by the `regex` crate (linear time,
  1 MiB size limit). Nothing is passed to a shell, a dynamic loader or an interpreter.
- **Memory bounds.** Each file is read only after its size equals the pinned size (149 MB in all);
  the safetensors header is at most 64 KiB; shapes must match the constants; a text is cut at 3,584
  characters and 512 tokens before pooling; search streams `vectors.bin` with an 8 MiB buffer;
  sidecar records are fixed size and the header JSON is at most 4 KiB.
- **Files and permissions.** `model/` lives in the app data folder, created with mode 0700 on Unix
  like the attachment folders. The vectors are derived from mail content, so they get the same
  protection as the index (same folder) and are deleted with the mailbox.
- **Privacy statement** for the docs: the download sends an HTTPS request to Hugging Face, which
  sees the IP address of the computer and the file names; nothing about the user's mail is sent.

## 14. Tests (TDD)

- Rust: safetensors parser (valid, truncated, oversized header, wrong dtype, wrong shapes,
  overlapping offsets); tokenizer against the mini fixture; encode (empty text, only unknown
  characters, truncation at 512 tokens, normalisation); quantisation round trip; sidecar (write,
  reload, partial trailing record, superseded records, compaction, header mismatch, generation
  change with fingerprints); semantic and hybrid search on a fixture index with a tiny fake model
  (a dimension 8 table whose vectors make the expected neighbours obvious); RRF ordering and ties;
  filters keep filtering; warnings; similar messages with vectors. The installer refuses plain
  HTTP, so it is tested through a `Fetcher` trait with an in-memory implementation (checksum
  mismatch, oversized body, resume, cancellation, disk full, redirect refused, atomic rename); the
  real-network test is `#[ignore]`.
- Frontend (vitest): store logic of the prompt (ask, snooze, never), AI search toggle, mode passed to
  `search`, warnings and badge, settings section states, i18n keys in both languages.
- Mock (`src/api/mock.ts`): `ModelStatus` in `localStorage`, a simulated install with progress
  events, `hybrid` search through a small synonym table over the mock messages (French and English
  topics) so the E2E tests can exercise the toggle. Playwright: prompt buttons, install progress,
  toggle on and off, badge, settings removal.

## 15. Files

Backend (new): `src-tauri/src/semantic/{mod.rs, model.rs, tokenizer.rs, store.rs, job.rs,
install.rs, rank.rs}`. Backend (changed): `lib.rs` (commands, events), `state.rs` (model handle,
job queue, swap of `vectors.bin`, `MailboxInfo.semantic`), `commands/mod.rs`, `settings.rs`,
`messages.rs`, `index/indexer.rs` (inline embedding), `index/search.rs` (filter without the text of
meaning), `index/similar.rs`, `index/multi.rs`, `mcp/tools.rs`, `cli/mod.rs`, `Cargo.toml`
(`spm_precompiled`, `ureq`, `tantivy-fst` made direct). Frontend: `src/api/{types.ts, index.ts,
tauri.ts, mock.ts, mockMessages.ts}`, `src/store.ts`, `src/i18n.ts`, `SearchBar.tsx`,
`SettingsDialog.tsx`, new `SemanticSection.tsx` and `ModelPrompt.tsx`. Contracts:
`docs/contracts.md`, `docs/messages.md`. Website (en and fr): a new page
`search/ai-search.md`, and updates of `about/privacy.md`, `settings/reference.md`,
`reading/similar-messages.md`, `about/changelog.md`, `mcp/overview.md` and the MCP tools page,
because they state that the app makes no network connection of its own. The new wording is "Mbox
Viewer makes no network connection of its own, except the download of the AI search model
when you start it."

## 16. Risks

- **Third-party copy of the int8 table.** The copy could disappear. Mitigation: pinned checksum
  (no tampering possible), verified row by row against the official revision, and the fallback to
  the official f32 file with local quantisation (531 MB, confirmed by the user).
- **Static embeddings are shallow.** They ignore word order and negation and can miss paraphrases
  that share no concept word (1 miss in 12 topic queries, 1 in 40 sanity trials). Hybrid ranking
  keeps every exact keyword match, and the badge tells the user which results come from meaning.
- **Tokenizer reimplementation drift.** Mitigated by the pinned `tokenizer.json`, the fixture
  tests and the full-model equivalence test (0 differences on 10,169 texts during the scout).
- **Hugging Face URLs and redirects** can change host names. The redirect allowlist accepts
  `*.hf.co`; a change of domain needs an app update (the failure is a clear
  `model_download_failed`).
- **Disk usage** grows by 28 MB per 100,000 messages. Settings shows it and "Remove the model"
  frees it.
- **First load costs** 0.35 s and 316 MB peak (JSON parsing of the 18.6 MB tokenizer). A later
  optimisation can cache the built FST and scores in a binary file next to the model.
