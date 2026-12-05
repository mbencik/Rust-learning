pub mod records;

use records::{decode_payload, read_record, Data, RecordType};
use std::collections::BTreeMap;
use std::io::Read;

#[derive(Debug)]
pub struct GdsError(pub String);

impl std::fmt::Display for GdsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GDSII error: {}", self.0)
    }
}

impl std::error::Error for GdsError {}

impl From<std::io::Error> for GdsError {
    fn from(e: std::io::Error) -> Self {
        GdsError(e.to_string())
    }
}

impl From<String> for GdsError {
    fn from(e: String) -> Self {
        GdsError(e)
    }
}

impl From<&str> for GdsError {
    fn from(e: &str) -> Self {
        GdsError(e.to_string())
    }
}

pub type Point = (i32, i32);

#[derive(Debug, Clone, Default)]
pub struct Boundary {
    pub layer: Option<i16>,
    pub datatype: Option<i16>,
    pub xy: Vec<Point>,
}

#[derive(Debug, Clone, Default)]
pub struct Path {
    pub layer: Option<i16>,
    pub datatype: Option<i16>,
    pub width: Option<i32>,
    pub path_type: i16,
    pub xy: Vec<Point>,
}

#[derive(Debug, Clone, Default)]
pub struct SRef {
    pub sname: Option<String>,
    pub xy: Vec<Point>,
    pub strans: u16,
    pub mag: Option<f64>,
    pub angle: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct ARef {
    pub sname: Option<String>,
    pub colrow: Option<(i16, i16)>,
    pub xy: Vec<Point>,
    pub strans: u16,
    pub mag: Option<f64>,
    pub angle: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Text {
    pub layer: Option<i16>,
    pub texttype: Option<i16>,
    pub presentation: Option<u16>,
    pub xy: Vec<Point>,
    pub string: Option<String>,
    pub strans: u16,
    pub mag: Option<f64>,
    pub angle: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct BoxElem {
    pub layer: Option<i16>,
    pub boxtype: Option<i16>,
    pub xy: Vec<Point>,
}

#[derive(Debug, Clone, Default)]
pub struct Node {
    pub layer: Option<i16>,
    pub nodetype: Option<i16>,
    pub xy: Vec<Point>,
}

#[derive(Debug, Clone)]
pub enum Element {
    Boundary(Boundary),
    Path(Path),
    SRef(SRef),
    ARef(ARef),
    Text(Text),
    Box(BoxElem),
    Node(Node),
}

impl Element {
    pub fn kind(&self) -> &'static str {
        match self {
            Element::Boundary(_) => "boundary",
            Element::Path(_) => "path",
            Element::SRef(_) => "sref",
            Element::ARef(_) => "aref",
            Element::Text(_) => "text",
            Element::Box(_) => "box",
            Element::Node(_) => "node",
        }
    }
}

#[derive(Debug, Default)]
pub struct Structure {
    pub name: String,
    pub elements: Vec<Element>,
}

impl Structure {
    pub fn by_kind(&self, kind: &str) -> Vec<&Element> {
        self.elements.iter().filter(|e| e.kind() == kind).collect()
    }
}

#[derive(Debug, Default)]
pub struct Library {
    pub name: String,
    pub version: Option<i16>,
    pub user_unit_per_db_unit: f64,
    pub meters_per_db_unit: f64,
    pub structures: BTreeMap<String, Structure>,
}

impl Library {
    pub fn structure(&self, name: &str) -> Option<&Structure> {
        self.structures.get(name)
    }

    pub fn top_cells(&self) -> Vec<&Structure> {
        let referenced: std::collections::HashSet<&str> = self
            .structures
            .values()
            .flat_map(|s| s.elements.iter())
            .filter_map(|e| match e {
                Element::SRef(r) => r.sname.as_deref(),
                Element::ARef(r) => r.sname.as_deref(),
                _ => None,
            })
            .collect();
        self.structures
            .values()
            .filter(|s| !referenced.contains(s.name.as_str()))
            .collect()
    }
}

fn pairs(xy: &[i32]) -> Result<Vec<Point>, GdsError> {
    if xy.len() % 2 != 0 {
        return Err(GdsError("XY record has odd number of coordinates".into()));
    }
    Ok(xy.chunks_exact(2).map(|c| (c[0], c[1])).collect())
}

enum OpenElement {
    Boundary(Boundary),
    Path(Path),
    SRef(SRef),
    ARef(ARef),
    Text(Text),
    Box(BoxElem),
    Node(Node),
}

impl OpenElement {
    fn apply(&mut self, rt: RecordType, data: &Data) -> Result<(), GdsError> {
        match (self, rt, data) {
            (OpenElement::Boundary(e), RecordType::Layer, Data::Int16(v)) => e.layer = Some(v[0]),
            (OpenElement::Boundary(e), RecordType::Datatype, Data::Int16(v)) => e.datatype = Some(v[0]),
            (OpenElement::Boundary(e), RecordType::Xy, Data::Int32(v)) => e.xy = pairs(v)?,
            (OpenElement::Path(e), RecordType::Layer, Data::Int16(v)) => e.layer = Some(v[0]),
            (OpenElement::Path(e), RecordType::Datatype, Data::Int16(v)) => e.datatype = Some(v[0]),
            (OpenElement::Path(e), RecordType::Width, Data::Int32(v)) => e.width = Some(v[0]),
            (OpenElement::Path(e), RecordType::PathType, Data::Int16(v)) => e.path_type = v[0],
            (OpenElement::Path(e), RecordType::Xy, Data::Int32(v)) => e.xy = pairs(v)?,
            (OpenElement::SRef(e), RecordType::SName, Data::Ascii(s)) => e.sname = Some(s.clone()),
            (OpenElement::SRef(e), RecordType::Xy, Data::Int32(v)) => e.xy = pairs(v)?,
            (OpenElement::SRef(e), RecordType::STrans, Data::BitArray(v)) => e.strans = *v,
            (OpenElement::SRef(e), RecordType::Mag, Data::Real64(v)) => e.mag = Some(v[0]),
            (OpenElement::SRef(e), RecordType::Angle, Data::Real64(v)) => e.angle = Some(v[0]),
            (OpenElement::ARef(e), RecordType::SName, Data::Ascii(s)) => e.sname = Some(s.clone()),
            (OpenElement::ARef(e), RecordType::ColRow, Data::Int16(v)) => e.colrow = Some((v[0], v[1])),
            (OpenElement::ARef(e), RecordType::Xy, Data::Int32(v)) => e.xy = pairs(v)?,
            (OpenElement::ARef(e), RecordType::STrans, Data::BitArray(v)) => e.strans = *v,
            (OpenElement::ARef(e), RecordType::Mag, Data::Real64(v)) => e.mag = Some(v[0]),
            (OpenElement::ARef(e), RecordType::Angle, Data::Real64(v)) => e.angle = Some(v[0]),
            (OpenElement::Text(e), RecordType::Layer, Data::Int16(v)) => e.layer = Some(v[0]),
            (OpenElement::Text(e), RecordType::TextType, Data::Int16(v)) => e.texttype = Some(v[0]),
            (OpenElement::Text(e), RecordType::Presentation, Data::BitArray(v)) => e.presentation = Some(*v),
            (OpenElement::Text(e), RecordType::Xy, Data::Int32(v)) => e.xy = pairs(v)?,
            (OpenElement::Text(e), RecordType::String, Data::Ascii(s)) => e.string = Some(s.clone()),
            (OpenElement::Text(e), RecordType::STrans, Data::BitArray(v)) => e.strans = *v,
            (OpenElement::Text(e), RecordType::Mag, Data::Real64(v)) => e.mag = Some(v[0]),
            (OpenElement::Text(e), RecordType::Angle, Data::Real64(v)) => e.angle = Some(v[0]),
            (OpenElement::Box(e), RecordType::Layer, Data::Int16(v)) => e.layer = Some(v[0]),
            (OpenElement::Box(e), RecordType::BoxType, Data::Int16(v)) => e.boxtype = Some(v[0]),
            (OpenElement::Box(e), RecordType::Xy, Data::Int32(v)) => e.xy = pairs(v)?,
            (OpenElement::Node(e), RecordType::Layer, Data::Int16(v)) => e.layer = Some(v[0]),
            (OpenElement::Node(e), RecordType::NodeType, Data::Int16(v)) => e.nodetype = Some(v[0]),
            (OpenElement::Node(e), RecordType::Xy, Data::Int32(v)) => e.xy = pairs(v)?,
            _ => {}
        }
        Ok(())
    }

    fn finish(self) -> Element {
        match self {
            OpenElement::Boundary(e) => Element::Boundary(e),
            OpenElement::Path(e) => Element::Path(e),
            OpenElement::SRef(e) => Element::SRef(e),
            OpenElement::ARef(e) => Element::ARef(e),
            OpenElement::Text(e) => Element::Text(e),
            OpenElement::Box(e) => Element::Box(e),
            OpenElement::Node(e) => Element::Node(e),
        }
    }
}

pub fn parse_gds<R: Read>(mut r: R) -> Result<Library, GdsError> {
    let mut lib = Library::default();
    let mut structure: Option<Structure> = None;
    let mut element: Option<OpenElement> = None;

    while let Some(rec) = read_record(&mut r)? {
        let data = decode_payload(rec.dtype, &rec.payload)?;
        match rec.rectype {
            RecordType::Header => {
                if let Data::Int16(v) = &data {
                    lib.version = v.first().copied();
                }
            }
            RecordType::LibName => {
                if let Data::Ascii(s) = &data {
                    lib.name = s.clone();
                }
            }
            RecordType::Units => {
                if let Data::Real64(v) = &data {
                    lib.user_unit_per_db_unit = v[0];
                    lib.meters_per_db_unit = v[1];
                }
            }
            RecordType::BgnStr => structure = Some(Structure::default()),
            RecordType::StrName => {
                let s = structure.as_mut().ok_or("STRNAME outside of a structure")?;
                if let Data::Ascii(name) = &data {
                    s.name = name.clone();
                }
            }
            RecordType::EndStr => {
                if let Some(s) = structure.take() {
                    lib.structures.insert(s.name.clone(), s);
                }
                element = None;
            }
            RecordType::Boundary => element = Some(OpenElement::Boundary(Boundary::default())),
            RecordType::Path => element = Some(OpenElement::Path(Path::default())),
            RecordType::SRef => element = Some(OpenElement::SRef(SRef::default())),
            RecordType::ARef => element = Some(OpenElement::ARef(ARef::default())),
            RecordType::Text => element = Some(OpenElement::Text(Text::default())),
            RecordType::Box => element = Some(OpenElement::Box(BoxElem::default())),
            RecordType::Node | RecordType::TextNode => element = Some(OpenElement::Node(Node::default())),
            RecordType::EndEl => {
                let el = element.take().ok_or("ENDEL without an open element")?;
                let s = structure.as_mut().ok_or("element outside of a structure")?;
                s.elements.push(el.finish());
            }
            other => {
                if let Some(el) = element.as_mut() {
                    el.apply(other, &data)?;
                }
            }
        }
    }

    if structure.is_some() || element.is_some() {
        return Err(GdsError("file ended inside a structure or element".into()));
    }
    Ok(lib)
}

pub fn read_file<P: AsRef<std::path::Path>>(path: P) -> Result<Library, GdsError> {
    let f = std::fs::File::open(path)?;
    parse_gds(std::io::BufReader::new(f))
}
