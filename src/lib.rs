use pyo3_polars::PolarsAllocator;

pub mod decode;
mod expr;

#[global_allocator]
static ALLOC: PolarsAllocator = PolarsAllocator::new();
