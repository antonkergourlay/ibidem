//! Strict reader of the model table (`model.safetensors`): our own bounded parser, no code from
//! the file is ever run. Layout: `u64` LE header length (at most [`MAX_HEADER_BYTES`]), a JSON
//! object naming exactly the expected tensors (plus an optional `__metadata__`), then the tensor
//! data, contiguous, covering the rest of the file exactly.
//!
//! - int8 layout ([`Table`]): `embeddings` I8 `[rows, dim]` and `weights` F32 `[rows]` (the scale
//!   of each row).
//! - official f32 layout (fallback install only, [`quantize_f32_file`]): `embeddings` F32
//!   `[rows, dim]`, quantised locally into the int8 layout.
//!
//! Anything else is `model_unreadable`.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;

use serde::Deserialize;

use super::{ModelSpec, unreadable};
use crate::error::Result;

/// Largest accepted JSON header.
pub const MAX_HEADER_BYTES: u64 = 64 * 1024;

#[derive(Debug, Deserialize)]
struct TensorJson {
    dtype: String,
    shape: Vec<u64>,
    data_offsets: [u64; 2],
}

/// One tensor of the header, checked against its expected dtype and shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    start: usize,
    end: usize,
}

/// `(header length, parsed header)`; the header is at most [`MAX_HEADER_BYTES`] and must hold
/// exactly `names` (plus an optional `__metadata__` object).
fn header<'a>(bytes: &[u8], names: &[&'a str]) -> Result<(usize, BTreeMap<&'a str, TensorJson>)> {
    let len_bytes: [u8; 8] = bytes
        .get(..8)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(unreadable)?;
    let header_len = u64::from_le_bytes(len_bytes);
    if header_len == 0 || header_len > MAX_HEADER_BYTES {
        return Err(unreadable());
    }
    let header_len = usize::try_from(header_len).map_err(|_| unreadable())?;
    let text = bytes.get(8..8 + header_len).ok_or_else(unreadable)?;
    let raw: BTreeMap<String, serde_json::Value> =
        serde_json::from_slice(text).map_err(|_| unreadable())?;
    let mut out = BTreeMap::new();
    for (key, value) in raw {
        if key == "__metadata__" {
            if !value.is_object() {
                return Err(unreadable());
            }
            continue;
        }
        let name = names.iter().find(|n| **n == key).ok_or_else(unreadable)?;
        let tensor: TensorJson = serde_json::from_value(value).map_err(|_| unreadable())?;
        out.insert(*name, tensor);
    }
    if out.len() != names.len() {
        return Err(unreadable());
    }
    Ok((8 + header_len, out))
}

/// Checks dtypes, shapes, sizes and contiguity of the tensors against the data length; returns
/// the spans in the order of `expected`.
fn spans(
    tensors: &BTreeMap<&str, TensorJson>,
    expected: &[(&str, &str, Vec<u64>, u64)],
    data_len: u64,
) -> Result<Vec<Span>> {
    let mut found = Vec::with_capacity(expected.len());
    for (name, dtype, shape, elem) in expected {
        let t = tensors.get(name).ok_or_else(unreadable)?;
        if t.dtype != *dtype || t.shape != *shape {
            return Err(unreadable());
        }
        let count = shape
            .iter()
            .try_fold(1u64, |acc, d| acc.checked_mul(*d))
            .and_then(|n| n.checked_mul(*elem))
            .ok_or_else(unreadable)?;
        let [start, end] = t.data_offsets;
        if end < start || end - start != count {
            return Err(unreadable());
        }
        found.push((start, end));
    }
    let mut sorted = found.clone();
    sorted.sort_unstable();
    let mut cursor = 0u64;
    for (start, end) in &sorted {
        if *start != cursor {
            return Err(unreadable());
        }
        cursor = *end;
    }
    if cursor != data_len {
        return Err(unreadable());
    }
    found
        .into_iter()
        .map(|(start, end)| {
            Ok(Span {
                start: usize::try_from(start).map_err(|_| unreadable())?,
                end: usize::try_from(end).map_err(|_| unreadable())?,
            })
        })
        .collect()
}

/// int8 table of a model: row `i` is `data[i * dim..(i + 1) * dim]` (as `i8`) times `scales[i]`.
pub struct Table {
    /// The whole file; the rows start at `offset` (no copy of the 128 MB table).
    bytes: Vec<u8>,
    offset: usize,
    pub rows: usize,
    pub dim: usize,
    scales: Vec<f32>,
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Table")
            .field("rows", &self.rows)
            .field("dim", &self.dim)
            .finish()
    }
}

impl Table {
    /// Parses an int8 table whose shape must be `spec.rows x spec.dim`.
    pub fn parse(bytes: Vec<u8>, spec: ModelSpec) -> Result<Table> {
        let (data_start, tensors) = header(&bytes, &["embeddings", "weights"])?;
        let rows = spec.rows as u64;
        let dim = spec.dim as u64;
        let data_len = (bytes.len() - data_start) as u64;
        let spans = spans(
            &tensors,
            &[
                ("embeddings", "I8", vec![rows, dim], 1),
                ("weights", "F32", vec![rows], 4),
            ],
            data_len,
        )?;
        let (emb, weights) = match spans.as_slice() {
            [emb, weights] => (*emb, *weights),
            _ => return Err(unreadable()),
        };
        let scale_bytes = bytes
            .get(data_start + weights.start..data_start + weights.end)
            .ok_or_else(unreadable)?;
        let scales: Vec<f32> = scale_bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        if scales.iter().any(|s| !s.is_finite()) {
            return Err(unreadable());
        }
        Ok(Table {
            bytes,
            offset: data_start + emb.start,
            rows: spec.rows,
            dim: spec.dim,
            scales,
        })
    }

    /// Adds `row(id) * scale(id)` to `acc` (`acc.len() == dim`); unknown ids are ignored.
    pub fn add_row(&self, id: usize, acc: &mut [f32]) {
        if id >= self.rows {
            return;
        }
        let scale = self.scales[id];
        let start = self.offset + id * self.dim;
        if let Some(row) = self.bytes.get(start..start + self.dim) {
            for (a, q) in acc.iter_mut().zip(row) {
                *a += f32::from(*q as i8) * scale;
            }
        }
    }
}

/// Number of rows of an int8 table (header only; tests and diagnostics).
pub fn peek_rows(bytes: &[u8]) -> Option<usize> {
    let (_, tensors) = header(bytes, &["embeddings", "weights"]).ok()?;
    let shape = &tensors.get("weights")?.shape;
    usize::try_from(*shape.first()?).ok()
}

/// JSON header (padded to 8 bytes) of the int8 table written by [`quantize_f32_file`].
fn int8_header(spec: ModelSpec) -> Vec<u8> {
    let emb_len = spec.rows * spec.dim;
    let weights_len = spec.rows * 4;
    let out_header = format!(
        "{{\"embeddings\":{{\"dtype\":\"I8\",\"shape\":[{r},{d}],\"data_offsets\":[0,{e}]}},\
         \"weights\":{{\"dtype\":\"F32\",\"shape\":[{r}],\"data_offsets\":[{e},{w}]}}}}",
        r = spec.rows,
        d = spec.dim,
        e = emb_len,
        w = emb_len + weights_len,
    );
    let mut out_header = out_header.into_bytes();
    while out_header.len() % 8 != 0 {
        out_header.push(b' ');
    }
    out_header
}

/// Exact size of the int8 table that [`quantize_f32_file`] writes for `spec` (the table of a
/// fallback install).
pub fn int8_table_size(spec: ModelSpec) -> u64 {
    (8 + int8_header(spec).len() + spec.rows * spec.dim + spec.rows * 4) as u64
}

/// Quantises an official f32 table (`embeddings` F32 `[rows, dim]`, nothing else) read from
/// `source` into the int8 layout written to `target`, row by row (bounded memory): `scale =
/// max|x| / 127`, `q = round(x / scale)` clamped to `[-127, 127]` (a zero row keeps scale 0).
/// `cancel` is checked every 4,096 rows.
pub fn quantize_f32_file(
    source: &Path,
    target: &Path,
    spec: ModelSpec,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<()> {
    let file = std::fs::File::open(source)?;
    let total = file.metadata()?.len();
    let mut reader = std::io::BufReader::with_capacity(1 << 20, file);
    let mut len_bytes = [0u8; 8];
    reader.read_exact(&mut len_bytes)?;
    let header_len = u64::from_le_bytes(len_bytes);
    if header_len == 0 || header_len > MAX_HEADER_BYTES {
        return Err(unreadable());
    }
    let mut head = vec![0u8; usize::try_from(header_len).map_err(|_| unreadable())?];
    reader.read_exact(&mut head)?;
    let mut framed = len_bytes.to_vec();
    framed.extend_from_slice(&head);
    let (data_start, tensors) = header(&framed, &["embeddings"])?;
    let rows = spec.rows as u64;
    let dim = spec.dim as u64;
    spans(
        &tensors,
        &[("embeddings", "F32", vec![rows, dim], 4)],
        total.saturating_sub(data_start as u64),
    )?;

    let out_header = int8_header(spec);
    let out = std::fs::File::create(target)?;
    let mut writer = std::io::BufWriter::with_capacity(1 << 20, out);
    writer.write_all(&(out_header.len() as u64).to_le_bytes())?;
    writer.write_all(&out_header)?;
    let mut scales = Vec::with_capacity(spec.rows);
    let mut row = vec![0u8; spec.dim * 4];
    let mut values = vec![0f32; spec.dim];
    let mut quantised = vec![0u8; spec.dim];
    for i in 0..spec.rows {
        if i % 4096 == 0 && cancel.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(crate::error::AppError::Cancelled);
        }
        reader.read_exact(&mut row)?;
        for (v, c) in values.iter_mut().zip(row.as_chunks::<4>().0) {
            *v = f32::from_le_bytes(*c);
        }
        let scale = quantize_row(&values, &mut quantised);
        scales.push(scale);
        writer.write_all(&quantised)?;
    }
    for scale in scales {
        writer.write_all(&scale.to_le_bytes())?;
    }
    let file = writer.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(())
}

/// Symmetric int8 quantisation of one row into `out` (as `u8` bytes of `i8` values); returns the
/// scale.
pub fn quantize_row(values: &[f32], out: &mut [u8]) -> f32 {
    let max = values
        .iter()
        .filter(|v| v.is_finite())
        .fold(0f32, |m, v| m.max(v.abs()));
    let scale = max / 127.0;
    for (o, v) in out.iter_mut().zip(values) {
        let q = if scale > 0.0 && v.is_finite() {
            (v / scale).round().clamp(-127.0, 127.0) as i8
        } else {
            0
        };
        *o = q as u8;
    }
    scale
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(rows: usize, dim: usize) -> ModelSpec {
        ModelSpec {
            rows,
            dim,
            max_chars: 100,
            max_tokens: 10,
        }
    }

    fn file(header: &str, data: &[u8]) -> Vec<u8> {
        let mut out = (header.len() as u64).to_le_bytes().to_vec();
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(data);
        out
    }

    /// 2 rows of dimension 3 + 2 scales.
    fn valid() -> Vec<u8> {
        let header = r#"{"__metadata__":{"format":"pt"},"embeddings":{"dtype":"I8","shape":[2,3],"data_offsets":[0,6]},"weights":{"dtype":"F32","shape":[2],"data_offsets":[6,14]}}"#;
        let mut data = vec![1u8, 2, 3, 0xFF, 0x80, 0];
        data.extend_from_slice(&0.5f32.to_le_bytes());
        data.extend_from_slice(&2.0f32.to_le_bytes());
        file(header, &data)
    }

    #[test]
    fn a_valid_table_gives_scaled_rows() {
        let table = Table::parse(valid(), spec(2, 3)).expect("table");
        let mut acc = vec![0f32; 3];
        table.add_row(0, &mut acc);
        assert_eq!(acc, vec![0.5, 1.0, 1.5]);
        let mut acc = vec![0f32; 3];
        table.add_row(1, &mut acc);
        assert_eq!(acc, vec![-2.0, -256.0, 0.0]);
        table.add_row(7, &mut acc);
        assert_eq!(acc, vec![-2.0, -256.0, 0.0]);
        assert_eq!(peek_rows(&valid()), Some(2));
    }

    #[test]
    fn the_fake_fixture_parses() {
        let spec = crate::model::test_support::fake_spec();
        let bytes =
            std::fs::read(crate::model::test_support::fixtures().join("fake/model.safetensors"))
                .expect("fixture");
        let table = Table::parse(bytes, spec).expect("table");
        assert_eq!(table.dim, 8);
        assert!(table.rows > 100);
    }

    fn rejects(bytes: Vec<u8>, spec: ModelSpec) {
        let err = Table::parse(bytes, spec).expect_err("must be refused");
        assert_eq!(
            err.code(),
            Some(crate::messages::ErrorCode::ModelUnreadable)
        );
    }

    #[test]
    fn truncated_or_oversized_files_are_refused() {
        let mut truncated = valid();
        truncated.pop();
        rejects(truncated, spec(2, 3));
        let mut longer = valid();
        longer.push(0);
        rejects(longer, spec(2, 3));
        rejects(vec![1, 2, 3], spec(2, 3));
        // Header longer than 64 KiB.
        let mut huge = (MAX_HEADER_BYTES + 1).to_le_bytes().to_vec();
        huge.extend(std::iter::repeat_n(b' ', 70_000));
        rejects(huge, spec(2, 3));
        // Header length beyond the file.
        let mut beyond = 1000u64.to_le_bytes().to_vec();
        beyond.extend_from_slice(b"{}");
        rejects(beyond, spec(2, 3));
    }

    #[test]
    fn wrong_dtypes_shapes_offsets_and_keys_are_refused() {
        rejects(valid(), spec(3, 3));
        rejects(valid(), spec(2, 4));
        let cases = [
            // Wrong dtype.
            r#"{"embeddings":{"dtype":"U8","shape":[2,3],"data_offsets":[0,6]},"weights":{"dtype":"F32","shape":[2],"data_offsets":[6,14]}}"#,
            // Overlapping offsets.
            r#"{"embeddings":{"dtype":"I8","shape":[2,3],"data_offsets":[0,6]},"weights":{"dtype":"F32","shape":[2],"data_offsets":[4,12]}}"#,
            // Gap between the tensors.
            r#"{"embeddings":{"dtype":"I8","shape":[2,3],"data_offsets":[0,6]},"weights":{"dtype":"F32","shape":[2],"data_offsets":[7,15]}}"#,
            // Unknown tensor.
            r#"{"embeddings":{"dtype":"I8","shape":[2,3],"data_offsets":[0,6]},"weights":{"dtype":"F32","shape":[2],"data_offsets":[6,14]},"extra":{"dtype":"I8","shape":[0],"data_offsets":[14,14]}}"#,
            // Missing tensor.
            r#"{"embeddings":{"dtype":"I8","shape":[2,3],"data_offsets":[0,6]}}"#,
            // Length that does not match the shape.
            r#"{"embeddings":{"dtype":"I8","shape":[2,3],"data_offsets":[0,5]},"weights":{"dtype":"F32","shape":[2],"data_offsets":[5,14]}}"#,
            // Not JSON.
            "not json",
        ];
        let mut data = vec![0u8; 6];
        data.extend_from_slice(&[0u8; 8]);
        for header in cases {
            rejects(file(header, &data), spec(2, 3));
        }
        // Non-finite scale.
        let header = r#"{"embeddings":{"dtype":"I8","shape":[2,3],"data_offsets":[0,6]},"weights":{"dtype":"F32","shape":[2],"data_offsets":[6,14]}}"#;
        let mut nan = vec![0u8; 6];
        nan.extend_from_slice(&f32::NAN.to_le_bytes());
        nan.extend_from_slice(&1f32.to_le_bytes());
        rejects(file(header, &nan), spec(2, 3));
    }

    #[test]
    fn quantisation_follows_the_documented_recipe() {
        let mut out = [0u8; 4];
        let scale = quantize_row(&[1.27, -0.635, 0.0, 0.004], &mut out);
        assert!((scale - 0.01).abs() < 1e-7);
        assert_eq!(out.map(|b| b as i8), [127, -64, 0, 0]);
        let scale = quantize_row(&[0.0, 0.0], &mut out[..2]);
        assert_eq!(scale, 0.0);
    }

    #[test]
    fn an_f32_table_is_quantised_into_the_int8_layout() {
        let dir = tempfile::tempdir().expect("tempdir");
        let header = r#"{"embeddings":{"dtype":"F32","shape":[2,2],"data_offsets":[0,16]}}"#;
        let mut data = Vec::new();
        for v in [1.0f32, -0.5, 0.0, 2.54] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        let source = dir.path().join("f32.safetensors");
        std::fs::write(&source, file(header, &data)).expect("write");
        let target = dir.path().join("model.safetensors");
        let cancel = std::sync::atomic::AtomicBool::new(false);
        quantize_f32_file(&source, &target, spec(2, 2), &cancel).expect("quantise");
        let table = Table::parse(std::fs::read(&target).expect("read"), spec(2, 2)).expect("int8");
        let mut acc = vec![0f32; 2];
        table.add_row(0, &mut acc);
        assert!(
            (acc[0] - 1.0).abs() < 1e-6 && (acc[1] + 0.5).abs() < 0.01,
            "{acc:?}"
        );
        let mut acc = vec![0f32; 2];
        table.add_row(1, &mut acc);
        assert!(
            acc[0].abs() < 1e-6 && (acc[1] - 2.54).abs() < 1e-5,
            "{acc:?}"
        );
        // An int8 file is not an f32 table.
        let again = dir.path().join("again.safetensors");
        assert!(quantize_f32_file(&target, &again, spec(2, 2), &cancel).is_err());
    }
}
