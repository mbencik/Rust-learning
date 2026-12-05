use gdsii::records::{decode_real8, read_record};
use gdsii::{parse_gds, Element};
use std::io::Cursor;

fn rec(rectype: u8, dtype: u8, payload: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&((4 + payload.len()) as u16).to_be_bytes());
    v.push(rectype);
    v.push(dtype);
    v.extend_from_slice(payload);
    v
}

fn i16s(vals: &[i16]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn i32s(vals: &[i32]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn ascii(s: &str) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    if b.len() % 2 == 1 {
        b.push(0);
    }
    b
}

fn real8(x: f64) -> Vec<u8> {
    if x == 0.0 {
        return vec![0u8; 8];
    }
    let sign = if x < 0.0 { 0x80u8 } else { 0 };
    let mut x = x.abs();
    let mut exp = 64i32;
    while x >= 1.0 {
        x /= 16.0;
        exp += 1;
    }
    while x < 1.0 / 16.0 {
        x *= 16.0;
        exp -= 1;
    }
    let mant = (x * (1u64 << 56) as f64) as u64;
    let mut out = vec![sign | exp as u8];
    out.extend_from_slice(&mant.to_be_bytes()[1..]);
    out
}

fn build_sample() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(rec(0x00, 2, &i16s(&[600])));
    out.extend(rec(0x01, 2, &i16s(&[2024, 1, 1, 0, 0, 0, 2024, 1, 1, 0, 0, 0])));
    out.extend(rec(0x02, 6, &ascii("CHIP")));
    let mut units = real8(0.001);
    units.extend(real8(1e-9));
    out.extend(rec(0x03, 5, &units));
    // structure TOP
    out.extend(rec(0x05, 2, &i16s(&[2024, 1, 1, 0, 0, 0, 2024, 1, 1, 0, 0, 0])));
    out.extend(rec(0x06, 6, &ascii("TOP")));
    out.extend(rec(0x08, 0, &[]));
    out.extend(rec(0x0D, 2, &i16s(&[1])));
    out.extend(rec(0x0E, 2, &i16s(&[0])));
    out.extend(rec(0x10, 3, &i32s(&[0, 0, 1000, 0, 1000, 1000, 0, 1000, 0, 0])));
    out.extend(rec(0x11, 0, &[]));
    out.extend(rec(0x09, 0, &[]));
    out.extend(rec(0x0D, 2, &i16s(&[2])));
    out.extend(rec(0x0E, 2, &i16s(&[0])));
    out.extend(rec(0x0F, 3, &i32s(&[100])));
    out.extend(rec(0x21, 2, &i16s(&[4])));
    out.extend(rec(0x10, 3, &i32s(&[0, 0, 500, 500])));
    out.extend(rec(0x11, 0, &[]));
    out.extend(rec(0x0C, 0, &[]));
    out.extend(rec(0x0D, 2, &i16s(&[3])));
    out.extend(rec(0x16, 2, &i16s(&[0])));
    out.extend(rec(0x10, 3, &i32s(&[10, 10])));
    out.extend(rec(0x19, 6, &ascii("HELLO")));
    out.extend(rec(0x11, 0, &[]));
    out.extend(rec(0x07, 0, &[]));
    // structure CHILD with an sref to TOP
    out.extend(rec(0x05, 2, &i16s(&[2024, 1, 1, 0, 0, 0, 2024, 1, 1, 0, 0, 0])));
    out.extend(rec(0x06, 6, &ascii("CHILD")));
    out.extend(rec(0x0A, 0, &[]));
    out.extend(rec(0x12, 6, &ascii("TOP")));
    out.extend(rec(0x1A, 1, &0x8000u16.to_be_bytes()));
    out.extend(rec(0x1B, 5, &real8(2.0)));
    out.extend(rec(0x1C, 5, &real8(90.0)));
    out.extend(rec(0x10, 3, &i32s(&[50, 50])));
    out.extend(rec(0x11, 0, &[]));
    out.extend(rec(0x07, 0, &[]));
    out.extend(rec(0x04, 0, &[]));
    out
}

#[test]
fn real8_roundtrip() {
    for v in [0.0, 1.0, -1.0, 0.001, 1e-9, 2.0, 90.0, -123.456] {
        let enc = real8(v);
        let dec = decode_real8(&enc).unwrap();
        assert!((dec - v).abs() < 1e-12 * v.abs().max(1e-300) + 1e-15, "{v} -> {dec}");
    }
}

#[test]
fn record_stream() {
    let data = rec(0x02, 6, &ascii("LIB"));
    let mut cur = Cursor::new(data);
    let r = read_record(&mut cur).unwrap().unwrap();
    assert_eq!(r.rectype, gdsii::records::RecordType::LibName);
    assert!(read_record(&mut cur).unwrap().is_none());
}

#[test]
fn truncated_record_errors() {
    let mut cur = Cursor::new(vec![0x00, 0x10, 0x00]);
    assert!(read_record(&mut cur).is_err());
}

#[test]
fn library_header() {
    let lib = parse_gds(Cursor::new(build_sample())).unwrap();
    assert_eq!(lib.name, "CHIP");
    assert_eq!(lib.version, Some(600));
    assert!((lib.user_unit_per_db_unit - 0.001).abs() < 1e-15);
    assert!((lib.meters_per_db_unit - 1e-9).abs() < 1e-24);
}

#[test]
fn structures_and_elements() {
    let lib = parse_gds(Cursor::new(build_sample())).unwrap();
    assert_eq!(lib.structures.len(), 2);
    let top = lib.structure("TOP").unwrap();
    assert_eq!(top.elements.len(), 3);

    match &top.elements[0] {
        Element::Boundary(b) => {
            assert_eq!(b.layer, Some(1));
            assert_eq!(b.datatype, Some(0));
            assert_eq!(b.xy.len(), 5);
            assert_eq!(b.xy[0], (0, 0));
            assert_eq!(b.xy[4], (0, 0));
        }
        other => panic!("expected boundary, got {}", other.kind()),
    }
    match &top.elements[1] {
        Element::Path(p) => {
            assert_eq!(p.layer, Some(2));
            assert_eq!(p.width, Some(100));
            assert_eq!(p.path_type, 4);
            assert_eq!(p.xy, vec![(0, 0), (500, 500)]);
        }
        other => panic!("expected path, got {}", other.kind()),
    }
    match &top.elements[2] {
        Element::Text(t) => {
            assert_eq!(t.layer, Some(3));
            assert_eq!(t.string.as_deref(), Some("HELLO"));
            assert_eq!(t.xy, vec![(10, 10)]);
        }
        other => panic!("expected text, got {}", other.kind()),
    }
}

#[test]
fn sref_transform() {
    let lib = parse_gds(Cursor::new(build_sample())).unwrap();
    let child = lib.structure("CHILD").unwrap();
    match &child.elements[0] {
        Element::SRef(s) => {
            assert_eq!(s.sname.as_deref(), Some("TOP"));
            assert_eq!(s.xy, vec![(50, 50)]);
            assert_eq!(s.strans, 0x8000);
            assert!((s.mag.unwrap() - 2.0).abs() < 1e-12);
            assert!((s.angle.unwrap() - 90.0).abs() < 1e-9);
        }
        other => panic!("expected sref, got {}", other.kind()),
    }
}

#[test]
fn top_cells() {
    let lib = parse_gds(Cursor::new(build_sample())).unwrap();
    let tops: Vec<&str> = lib.top_cells().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(tops, vec!["CHILD"]);
}

#[test]
fn truncated_file_errors() {
    let data = build_sample();
    let cut = &data[..data.len() - 3];
    assert!(parse_gds(Cursor::new(cut)).is_err());
}
