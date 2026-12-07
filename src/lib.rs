use pyo3_polars::PolarsAllocator;

mod expr;

#[global_allocator]
static ALLOC: PolarsAllocator = PolarsAllocator::new();
