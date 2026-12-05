use std::io::{self, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordType {
    Header,
    BgnLib,
    LibName,
    Units,
    EndLib,
    BgnStr,
    StrName,
    EndStr,
    Boundary,
    Path,
    SRef,
    ARef,
    Text,
    Layer,
    Datatype,
    Width,
    Xy,
    EndEl,
    SName,
    ColRow,
    TextNode,
    Node,
    TextType,
    Presentation,
    String,
    STrans,
    Mag,
    Angle,
    PathType,
    ElFlags,
    NodeType,
    Box,
    BoxType,
    Plex,
    Other(u8),
}

impl RecordType {
    pub fn from_u8(v: u8) -> RecordType {
        use RecordType::*;
        match v {
            0x00 => Header,
            0x01 => BgnLib,
            0x02 => LibName,
            0x03 => Units,
            0x04 => EndLib,
            0x05 => BgnStr,
            0x06 => StrName,
            0x07 => EndStr,
            0x08 => Boundary,
            0x09 => Path,
            0x0A => SRef,
            0x0B => ARef,
            0x0C => Text,
            0x0D => Layer,
            0x0E => Datatype,
            0x0F => Width,
            0x10 => Xy,
            0x11 => EndEl,
            0x12 => SName,
            0x13 => ColRow,
            0x14 => TextNode,
            0x15 => Node,
            0x16 => TextType,
            0x17 => Presentation,
            0x19 => String,
            0x1A => STrans,
            0x1B => Mag,
            0x1C => Angle,
            0x21 => PathType,
            0x26 => ElFlags,
            0x2A => NodeType,
            0x2D => Box,
            0x2E => BoxType,
            0x2F => Plex,
            other => Other(other),
        }
    }

    pub fn name(self) -> &'static str {
        use RecordType::*;
        match self {
            Header => "HEADER",
            BgnLib => "BGNLIB",
            LibName => "LIBNAME",
            Units => "UNITS",
            EndLib => "ENDLIB",
            BgnStr => "BGNSTR",
            StrName => "STRNAME",
            EndStr => "ENDSTR",
            Boundary => "BOUNDARY",
            Path => "PATH",
            SRef => "SREF",
            ARef => "AREF",
            Text => "TEXT",
            Layer => "LAYER",
            Datatype => "DATATYPE",
            Width => "WIDTH",
            Xy => "XY",
            EndEl => "ENDEL",
            SName => "SNAME",
            ColRow => "COLROW",
            TextNode => "TEXTNODE",
            Node => "NODE",
            TextType => "TEXTTYPE",
            Presentation => "PRESENTATION",
            String => "STRING",
            STrans => "STRANS",
            Mag => "MAG",
            Angle => "ANGLE",
            PathType => "PATHTYPE",
            ElFlags => "ELFLAGS",
            NodeType => "NODETYPE",
            Box => "BOX",
            BoxType => "BOXTYPE",
            Plex => "PLEX",
            Other(v) => std::boxed::Box::leak(format!("UNKNOWN_0x{:02X}", v).into_boxed_str()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    None,
    BitArray(u16),
    Int16(Vec<i16>),
    Int32(Vec<i32>),
    Real32(Vec<f32>),
    Real64(Vec<f64>),
    Ascii(String),
}

#[derive(Debug, Clone)]
pub struct Record {
    pub rectype: RecordType,
    pub dtype: u8,
    pub payload: Vec<u8>,
}

pub fn decode_real8(b: &[u8]) -> Result<f64, String> {
    if b.len() != 8 {
        return Err("real64 payload must be 8 bytes".into());
    }
    let sign = if b[0] & 0x80 != 0 { -1.0 } else { 1.0 };
    let exp = (b[0] & 0x7F) as i32;
    let mant = u64::from_be_bytes([0, b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    if mant == 0 && exp == 0 {
        return Ok(0.0);
    }
    Ok(sign * (mant as f64 / (1u64 << 56) as f64) * 16f64.powi(exp - 64))
}

pub fn decode_real4(b: &[u8]) -> Result<f32, String> {
    if b.len() != 4 {
        return Err("real32 payload must be 4 bytes".into());
    }
    let sign = if b[0] & 0x80 != 0 { -1.0 } else { 1.0 };
    let exp = (b[0] & 0x7F) as i32;
    let mant = u32::from_be_bytes([0, b[1], b[2], b[3]]);
    if mant == 0 && exp == 0 {
        return Ok(0.0);
    }
    Ok(sign * (mant as f32 / (1u32 << 24) as f32) * 16f32.powi(exp - 64))
}

pub fn decode_payload(dtype: u8, payload: &[u8]) -> Result<Data, String> {
    match dtype {
        0 => {
            if !payload.is_empty() {
                return Err("no-data record has payload".into());
            }
            Ok(Data::None)
        }
        1 => {
            if payload.len() != 2 {
                return Err("bit array payload must be 2 bytes".into());
            }
            Ok(Data::BitArray(u16::from_be_bytes([payload[0], payload[1]])))
        }
        2 => {
            if payload.len() % 2 != 0 {
                return Err("int16 payload must have even length".into());
            }
            Ok(Data::Int16(
                payload
                    .chunks_exact(2)
                    .map(|c| i16::from_be_bytes([c[0], c[1]]))
                    .collect(),
            ))
        }
        3 => {
            if payload.len() % 4 != 0 {
                return Err("int32 payload must be a multiple of 4 bytes".into());
            }
            Ok(Data::Int32(
                payload
                    .chunks_exact(4)
                    .map(|c| i32::from_be_bytes([c[0], c[1], c[2], c[3]]))
                    .collect(),
            ))
        }
        4 => {
            if payload.len() % 4 != 0 {
                return Err("real32 payload must be a multiple of 4 bytes".into());
            }
            payload
                .chunks_exact(4)
                .map(|c| decode_real4(c).map(|v| v as f32))
                .collect::<Result<Vec<f32>, _>>()
                .map(Data::Real32)
        }
        5 => payload
            .chunks_exact(8)
            .map(decode_real8)
            .collect::<Result<Vec<f64>, _>>()
            .map(Data::Real64),
        6 => {
            let end = payload.iter().rposition(|&b| b != 0).map(|i| i + 1).unwrap_or(0);
            Ok(Data::Ascii(String::from_utf8_lossy(&payload[..end]).into_owned()))
        }
        other => Err(format!("unknown data type {}", other)),
    }
}

pub fn read_record<R: Read>(r: &mut R) -> io::Result<Option<Record>> {
    let mut header = [0u8; 4];
    let n = r.read(&mut header)?;
    if n == 0 {
        return Ok(None);
    }
    if n < 4 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "truncated record header"));
    }
    let length = u16::from_be_bytes([header[0], header[1]]) as usize;
    if length < 4 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("record length {} < 4", length),
        ));
    }
    let mut payload = vec![0u8; length - 4];
    r.read_exact(&mut payload)?;
    Ok(Some(Record {
        rectype: RecordType::from_u8(header[2]),
        dtype: header[3],
        payload,
    }))
}
