use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct PipelineObject {
    pub type_name: alloc::borrow::Cow<'static, str>,
    pub properties: Vec<Property>,
}
#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)] // The stream contract also admits nested values and unsigned counters.
pub enum PropertyValue {
    String(String),
    Int(i64),
    Float(f64),
    UInt(u64),
    Bool(bool),
    DateTime(i64),
    Null,
    Object(Box<PipelineObject>),
    Array(Vec<PropertyValue>),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub name: &'static str,
    pub value: PropertyValue,
}
impl From<&str> for PropertyValue {
    fn from(s: &str) -> Self {
        Self::String(s.into())
    }
}
impl fmt::Display for PropertyValue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::String(s) => f.write_str(s),
            Self::Float(n) => n.fmt(f),
            Self::Int(n) => n.fmt(f),
            Self::UInt(n) => n.fmt(f),
            Self::Bool(b) => f.write_str(if *b { "True" } else { "False" }),
            Self::DateTime(ns) => {
                // Shift by one Gregorian cycle so the unsigned calendar also handles pre-epoch times.
                let secs = ns.div_euclid(1_000_000_000) + 146097 * 86400;
                let (y, m, d, h, min, _) = sunlight_tui::fmt::unix_to_datetime(secs as u64);
                write!(f, "{:04}-{m:02}-{d:02} {h:02}:{min:02}", y - 400)
            }
            Self::Null => Ok(()),
            Self::Object(o) => o.fmt(f),
            Self::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    if i != 0 {
                        f.write_str(" ")?
                    }
                    v.fmt(f)?
                }
                Ok(())
            }
        }
    }
}
impl fmt::Display for PipelineObject {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.get("Name") {
            Some(v) => v.fmt(f),
            None => f.write_str(&self.type_name),
        }
    }
}
pub fn parts(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some(("", name)) => ("/", name),
        Some(pair) => pair,
        None => ("", path),
    }
}
pub fn extension(name: &str) -> &str {
    name.rfind('.')
        .filter(|i| *i + 1 < name.len())
        .map_or("", |i| &name[i..])
}
impl PipelineObject {
    pub fn new<const N: usize>(
        type_name: &'static str,
        fields: [(&'static str, PropertyValue); N],
    ) -> Self {
        Self {
            type_name: type_name.into(),
            properties: fields
                .into_iter()
                .map(|(name, value)| Property { name, value })
                .collect(),
        }
    }
    pub fn item(path: &str, directory: bool, len: i64, time: i64, readonly: bool) -> Self {
        use PropertyValue::*;
        let (parent, name) = parts(path);
        let name = if path == "/" { "/" } else { name };
        if directory {
            Self::new(
                "DirectoryInfo",
                [
                    ("Name", name.into()),
                    ("FullName", path.into()),
                    ("Parent", if path == "/" { Null } else { parent.into() }),
                    ("PSIsContainer", Bool(true)),
                    ("LastWriteTime", DateTime(time)),
                ],
            )
        } else {
            Self::new(
                "FileInfo",
                [
                    ("Name", name.into()),
                    ("FullName", path.into()),
                    ("Length", Int(len)),
                    ("LastWriteTime", DateTime(time)),
                    (
                        "Attributes",
                        if readonly { "ReadOnly" } else { "Normal" }.into(),
                    ),
                    ("Extension", extension(name).into()),
                    ("DirectoryName", parent.into()),
                    ("PSIsContainer", Bool(false)),
                ],
            )
        }
    }
    pub fn get(&self, name: &str) -> Option<&PropertyValue> {
        self.properties
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .map(|p| &p.value)
    }
    pub fn lookup(&self, name: &str, errors: &mut Vec<Self>) -> PropertyValue {
        self.get(name).cloned().unwrap_or_else(|| {
            errors.push(Self::error(
                "InvalidArgument",
                "PropertyNotFound",
                &self.to_string(),
                &format!("The property '{name}' cannot be found on this object."),
            ));
            PropertyValue::Null
        })
    }
    pub fn error(category: &str, id: &str, target: &str, message: &str) -> Self {
        Self::new(
            "ErrorRecord",
            [
                ("Exception", message.into()),
                ("CategoryInfo", category.into()),
                ("FullyQualifiedErrorId", id.into()),
                ("TargetObject", target.into()),
            ],
        )
    }
}
