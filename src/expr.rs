use std::path::PathBuf;

use polars::prelude::*;
use pyo3_polars::derive::polars_expr;
use pyo3_polars::export::polars_arrow::bitmap::Bitmap;
use serde::Deserialize;

use crate::dbc;
use crate::decode::{extract_raw, frame_matches, physical};

#[derive(Deserialize)]
struct DecodeKwargs {
    /// Absolute path, resolved by `pc.decode`.
    dbc: PathBuf,
    message: String,
    /// The message's signal names when `pc.decode` was called, in DBC order: the output fields.
    signals: Vec<String>,
}

/// The message as the DBC defines it now. Errors if its signals are no longer the output fields.
fn planned_message(kwargs: &DecodeKwargs, has_is_extended: bool) -> PolarsResult<dbc::Message> {
    let message = dbc::message(&kwargs.dbc, &kwargs.message, has_is_extended)
        .map_err(|e| polars_err!(ComputeError: "{e}"))?;
    let names = message.signals.iter().map(|signal| &signal.name);
    polars_ensure!(
        names.eq(kwargs.signals.iter()),
        ComputeError: "DBC file changed during the query: {}", kwargs.dbc.display()
    );
    Ok(message)
}

/// Output dtype: a Struct with one Float64 field per signal, in DBC order. Inputs are
/// `[data, id]` or `[data, id, is_extended]`; their dtypes are checked here, before any row.
fn decode_output(inputs: &[Field], kwargs: DecodeKwargs) -> PolarsResult<Field> {
    let [data, id, rest @ ..] = inputs else {
        polars_bail!(ComputeError: "decode expects the data and id columns as inputs");
    };
    let message = planned_message(&kwargs, !rest.is_empty())?;
    let at = format!("message '{}' ({:#X})", message.name, message.id);
    let (name, dtype) = (data.name(), data.dtype());
    polars_ensure!(
        dtype == &DataType::Binary,
        ComputeError: "{at}: column '{name}' is {dtype}, not Binary. Convert List[UInt8] with \
            pl.col(\"{name}\").cast(pl.Binary), Array[UInt8, n] with \
            pl.col(\"{name}\").cast(pl.List(pl.UInt8)).cast(pl.Binary)"
    );
    polars_ensure!(
        id.dtype().is_integer(),
        ComputeError: "{at}: column '{}' is {}, not an integer", id.name(), id.dtype()
    );
    if let Some(is_extended) = rest.first() {
        polars_ensure!(
            is_extended.dtype() == &DataType::Boolean,
            ComputeError: "{at}: column '{}' is {}, not Boolean", is_extended.name(), is_extended.dtype()
        );
    }
    let fields = kwargs
        .signals
        .iter()
        .map(|name| Field::new(name.as_str().into(), DataType::Float64))
        .collect();
    Ok(Field::new(data.name().clone(), DataType::Struct(fields)))
}

#[polars_expr(output_type_func_with_kwargs=decode_output)]
fn decode(inputs: &[Series], kwargs: DecodeKwargs) -> PolarsResult<Series> {
    decode_frames(inputs, &kwargs)
}

/// Decodes every row whose ID is the message into the planned Struct; other rows are null.
fn decode_frames(inputs: &[Series], kwargs: &DecodeKwargs) -> PolarsResult<Series> {
    let [data, id, rest @ ..] = inputs else {
        polars_bail!(ComputeError: "decode expects the data and id columns as inputs");
    };
    let message = planned_message(kwargs, !rest.is_empty())?;
    let at = format!("message '{}' ({:#X})", message.name, message.id);
    let len = data.len();
    for (role, input) in ["id", "is_extended"].into_iter().zip(&inputs[1..]) {
        polars_ensure!(
            input.len() == len,
            ComputeError: "{at}: data has {len} rows but {role} has {}; pass columns of the same \
                length, not literals", input.len()
        );
    }
    // Int128 holds every signed integer dtype exactly.
    if id.dtype().is_signed_integer()
        && let Some(negative) = id
            .cast(&DataType::Int128)?
            .i128()?
            .iter()
            .flatten()
            .find(|v| *v < 0)
    {
        polars_bail!(
            ComputeError: "{at}: column '{}' has negative value {negative}; CAN IDs are unsigned",
            id.name()
        );
    }
    // Not negative, so a failed cast means a value above u32::MAX.
    let ids = id.strict_cast(&DataType::UInt32).map_err(|_| {
        polars_err!(
            ComputeError: "{at}: column '{}' has a value above 0xFFFFFFFF; CAN IDs fit in 32 bits",
            id.name()
        )
    })?;
    let ids = ids.u32()?;
    let payloads = data.binary()?;
    let is_extended = rest.first().map(|s| s.bool()).transpose()?;

    let mut values: Vec<Vec<Option<f64>>> = vec![Vec::with_capacity(len); message.signals.len()];
    let mut valid = Vec::with_capacity(len);
    for row in 0..len {
        let ext = is_extended.map(|ext| ext.get(row));
        let frame = match (ids.get(row), payloads.get(row), ext) {
            (Some(can_id), Some(payload), None | Some(Some(_))) => {
                let ext = ext.flatten();
                frame_matches(can_id, ext, message.id, message.extended)
                    .map_err(|e| polars_err!(ComputeError: "{at}: {e}"))?
                    .then_some(payload)
            }
            _ => None,
        };
        valid.push(frame.is_some());
        for (signal, column) in message.signals.iter().zip(values.iter_mut()) {
            column.push(frame.and_then(|payload| {
                let raw = extract_raw(
                    payload,
                    signal.start_bit,
                    signal.length,
                    signal.order,
                    signal.signed,
                )?;
                Some(physical(raw, signal.factor, signal.offset))
            }));
        }
    }

    let fields: Vec<Series> = message
        .signals
        .iter()
        .zip(values)
        .map(|(signal, column)| {
            Float64Chunked::from_slice_options(signal.name.as_str().into(), &column).into_series()
        })
        .collect();
    let decoded = StructChunked::from_series(data.name().clone(), len, fields.iter())?
        .with_outer_validity(Some(Bitmap::from_iter(valid)));
    Ok(decoded.into_series())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_errors_when_dbc_signals_differ_from_the_planned_fields() {
        let path =
            std::env::temp_dir().join(format!("polars_can_{}_planned.dbc", std::process::id()));
        let dbc = "VERSION \"\"\n\nNS_ :\n\nBS_:\n\nBU_: X\n\n\
                   BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] \"\" X\n";
        std::fs::write(&path, dbc).expect("write temp DBC");
        let kwargs = DecodeKwargs {
            dbc: path.clone(),
            message: "ABS".to_string(),
            signals: vec!["Rpm".to_string()],
        };
        let inputs = [
            Series::new("data".into(), [&[0u8; 8][..]]),
            Series::new("id".into(), [0x1A0u32]),
        ];

        let err = decode_frames(&inputs, &kwargs).expect_err("changed DBC is rejected");

        let expected = format!("DBC file changed during the query: {}", path.display());
        assert!(err.to_string().contains(&expected), "{err}");
        let _ = std::fs::remove_file(path);
    }
}
