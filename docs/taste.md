# Taste — what good looks like in this repo

## Python API
Good: `pc.decode("data", id="id", dbc="vehicle.dbc", message="ABS_01")`
Bad:  `pc.CanDecoder(config=DecoderConfig(...)).run(df)` (classes and config objects for a one-call job)
- Use Polars vocabulary (`pl.col`, `scan_*`, `collect`). Don't invent new terms.
- Keyword-only arguments after the first column argument.

## Error messages
Good: `signal 'VehSpd' in message 'ABS_01' (0x1A0) does not fit an 8-byte payload: start bit 60, length 16`
Bad:  `Invalid signal`

## Rust
- Small pure functions. Their doc comment states units and bit-numbering convention.
- In bit math, prefer a plain loop you can read to a clever iterator chain.

## Tests
- Test names describe behavior: `motorola_signal_crossing_byte_boundary_reads_msb_first`
- One behavior per test. Hand-computed expected values carry a comment showing the arithmetic.
