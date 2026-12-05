# gdsii (Rust)

A dependency-free Rust reader for **GDSII** (Calma stream format), the binary
file format used to exchange integrated-circuit (chip) mask layout between
EDA tools and foundries.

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
