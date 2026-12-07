use polars::prelude::*;
use pyo3_polars::derive::polars_expr;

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
