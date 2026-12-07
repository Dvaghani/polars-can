use std::path::PathBuf;

use polars::prelude::*;
use pyo3_polars::derive::polars_expr;
use serde::Deserialize;

use crate::dbc;

#[derive(Deserialize)]
struct DecodeKwargs {
    /// Absolute path, resolved by `pc.decode`.
    dbc: PathBuf,
    message: String,
}

/// Output dtype: a Struct with one Float64 field per signal, in DBC order. Inputs are
/// `[data, id]` or `[data, id, is_extended]`.
fn decode_output(inputs: &[Field], kwargs: DecodeKwargs) -> PolarsResult<Field> {
    let data = inputs.first().ok_or_else(
        || polars_err!(ComputeError: "decode expects the data column as first input"),
    )?;
    let message = dbc::message(&kwargs.dbc, &kwargs.message, inputs.len() == 3)
        .map_err(|e| polars_err!(ComputeError: "{e}"))?;
    let fields = message
        .signals
        .iter()
        .map(|signal| Field::new(signal.name.as_str().into(), DataType::Float64))
        .collect();
    Ok(Field::new(data.name().clone(), DataType::Struct(fields)))
}

/// Row decoding lands in Phase 4b; until then collecting this expression is an error.
#[polars_expr(output_type_func_with_kwargs=decode_output)]
fn decode(_inputs: &[Series], kwargs: DecodeKwargs) -> PolarsResult<Series> {
    polars_bail!(ComputeError: "decoding rows of message '{}' is not implemented yet (Phase 4b)", kwargs.message)
}

/// Byte length of each payload; null stays null.
/// Placeholder that proves the plugin pipeline works. Deleted in Phase 4.
fn payload_len(data: &BinaryChunked) -> UInt32Chunked {
    // Polars binary views store lengths as u32, so the cast is lossless.
    data.apply_nonnull_values_generic(DataType::UInt32, |payload: &[u8]| payload.len() as u32)
}

#[polars_expr(output_type=UInt32)]
fn _payload_len(inputs: &[Series]) -> PolarsResult<Series> {
    let data = inputs
        .first()
        .ok_or_else(|| polars_err!(ComputeError: "_payload_len expects one input column"))?;
    Ok(payload_len(data.binary()?).into_series())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_len_counts_bytes_and_keeps_nulls() {
        let data = BinaryChunked::from_slice_options(
            "data".into(),
            &[Some(&[0x01, 0x02][..]), Some(&[][..]), None],
        );
        let out: Vec<Option<u32>> = payload_len(&data).iter().collect();
        assert_eq!(out, vec![Some(2), Some(0), None]);
    }
}
