use pyo3_polars::PolarsAllocator;

pub mod dbc;
pub mod decode;
mod expr;

#[global_allocator]
static ALLOC: PolarsAllocator = PolarsAllocator::new();

/// Python module `polars_can._polars_can`: checks run when `pc.decode` is called (D-024).
#[pyo3::pymodule]
mod _polars_can {
    use std::path::PathBuf;

    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;

    /// Returns the signal names of message `message` in the DBC at `dbc`, in DBC order.
    /// Raises ValueError if the message cannot be decoded. Same load + check code and cache as
    /// the expression.
    #[pyfunction]
    fn check_message(dbc: PathBuf, message: &str, has_is_extended: bool) -> PyResult<Vec<String>> {
        crate::dbc::message(&dbc, message, has_is_extended)
            .map(|message| {
                message
                    .signals
                    .into_iter()
                    .map(|signal| signal.name)
                    .collect()
            })
            .map_err(PyValueError::new_err)
    }
}
