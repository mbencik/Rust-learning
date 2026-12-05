# gdsii (Rust)

A dependency-free Rust reader for **GDSII** (Calma stream format), the binary
file format used to exchange integrated-circuit (chip) mask layout between
EDA tools and foundries.

## Standard compliance

This reader is implemented against the authoritative format specification:

- **Calma Company, "GDSII™ Stream Format Manual", Release 6.0, Documentation
  No. B97E060, February 1987** — the normative definition of the stream
  format (record structure, data types, record types, stream syntax).
  Publicly archived copy: [bitsavers.org](http://bitsavers.informatik.uni-stuttgart.de/pdf/calma/GDS_II_Stream_Format_Manual_6.0_Feb87.pdf)
  and [archive.org full text](https://archive.org/details/bitsavers_calmaGDSII.0Feb87_1367585).
- Record framing: 2-byte big-endian record length (including the 4-byte
  header), 1-byte record type, 1-byte data type — per manual §2.
- Data types 0–6 (none, bit array, int16, int32, real32, real64, ASCII),
  including the sign + excess-64 base-16 exponent + 56/24-bit mantissa real
  encoding — per manual §3.
- All 64 record types (HEADER 0x00 … LIBSECUR 0x3B) — per manual §4.
- Element model: boundary, path, sref, aref, text, node, box — per manual §C.4–C.10.

GDSII is the de facto industry standard for IC layout data exchange (originally
developed by Calma in the 1970s; format now associated with Cadence), registered
as MIME type `application/x-gdsii`, and largely superseded for new designs by
OASIS (ISO-standardized), though GDSII remains dominant for mask-shop handoff.
Background: [Wikipedia — GDSII](https://en.wikipedia.org/wiki/GDSII).

The implementation was cross-validated against the reference library
[`gdstk`](https://github.com/heitzmann/gdstk) 1.0.2 on generated files.

## Usage

Library:

```rust
let lib = gdsii::read_file("chip.gds")?;
println!("{} ({} cells)", lib.name, lib.structures.len());
for (name, cell) in &lib.structures {
    for el in &cell.elements {
        println!("{} {} {:?}", name, el.kind(), el);
    }
}
```

CLI:

```
cargo run -- chip.gds           # library + per-cell summary
cargo run -- chip.gds --dump    # every element with its attributes
```

## What it parses

- Record layer (`src/records.rs`): length-prefixed records (2-byte length,
  1-byte record type, 1-byte data type) and all seven GDSII data types,
  including the excess-64 base-16 `real32`/`real64` encoding used by
  UNITS, MAG and ANGLE.
- Structure layer (`src/lib.rs`): library header (HEADER, BGNLIB, LIBNAME,
  UNITS) and cells (BGNSTR/STRNAME/ENDSTR) with the seven element kinds —
  boundary, path, sref, aref, text, box, node — including STRANS/MAG/ANGLE
  transforms, COLROW, and PATHTYPE/WIDTH. `Library::top_cells()` reports
  cells no other cell references.

## Tests

```
cargo test
```
