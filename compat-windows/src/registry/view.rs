//! Read-only key view borrowed from one authorized snapshot. A view cannot
//! outlive its owner or be used to address another session's registry.
use super::{mapping, Error, Hive, Mapping, Registry, Value, Values};
use alloc::{borrow::Cow, string::String};

pub struct KeyView<'a> {
    hive: Hive,
    name: String,
    mapping: Mapping,
    values: Cow<'a, Values>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValueInfo {
    pub kind: u32,
    pub bytes: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum QueryError {
    Registry(Error),
    MoreData(ValueInfo),
}

impl Registry {
    pub fn open_key(&self, hive: Hive, path: &str) -> Result<KeyView<'_>, Error> {
        let mapping = mapping(hive, path)?;
        let name = super::key_name(path)?;
        let values = match mapping {
            Mapping::Private => Cow::Borrowed(self.keys.get(&name).ok_or(Error::NotFound)?),
            Mapping::VirtualReadOnly => Cow::Owned(self.values(hive, path)?),
            Mapping::Unsupported => return Err(Error::Unsupported),
        };
        Ok(KeyView {
            hive,
            name,
            mapping,
            values,
        })
    }
}

impl KeyView<'_> {
    pub fn hive(&self) -> Hive {
        self.hive
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn mapping(&self) -> Mapping {
        self.mapping
    }
    pub fn entries(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.values
            .iter()
            .map(|(name, value)| (name.as_str(), value))
    }

    /// RegQueryValueExW data representation. None requests only the size.
    /// No bytes are published on a short buffer.
    pub fn query_wide(
        &self,
        name: &str,
        output: Option<&mut [u8]>,
    ) -> Result<ValueInfo, QueryError> {
        let name = super::value_name(name).map_err(QueryError::Registry)?;
        let value = self
            .values
            .get(&name)
            .ok_or(QueryError::Registry(Error::NotFound))?;
        let (kind, bytes) = match value {
            Value::Sz(s) => (1, (s.encode_utf16().count() + 1) * 2),
            Value::Binary(data) => (3, data.len()),
            Value::Dword(_) => (4, 4),
            Value::Qword(_) => (11, 8),
        };
        let info = ValueInfo { kind, bytes };
        if let Some(output) = output {
            let Some(dest) = output.get_mut(..bytes) else {
                return Err(QueryError::MoreData(info));
            };
            match value {
                Value::Sz(s) => {
                    for (chunk, unit) in dest.chunks_exact_mut(2).zip(s.encode_utf16().chain([0])) {
                        chunk.copy_from_slice(&unit.to_le_bytes());
                    }
                }
                Value::Binary(data) => dest.copy_from_slice(data),
                Value::Dword(n) => dest.copy_from_slice(&n.to_le_bytes()),
                Value::Qword(n) => dest.copy_from_slice(&n.to_le_bytes()),
            }
        }
        Ok(info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enumeration_size_and_short_reads() {
        let mut registry = Registry::default();
        let hive = Hive::CurrentUser;
        registry.create(hive, "Software").unwrap();
        for (name, value) in [
            ("", Value::Sz("🌍".into())),
            ("n", Value::Qword(256)),
            ("b", Value::Binary(alloc::vec![])),
        ] {
            registry.set(hive, "Software", name, value).unwrap();
        }
        let key = registry.open_key(hive, "SOFTWARE").unwrap();
        assert_eq!(key.mapping(), Mapping::Private);
        assert_eq!(key.name(), "software");
        assert!(key.entries().map(|(n, _)| n).eq(["", "b", "n"]));
        let info = key.query_wide("", None).unwrap();
        assert_eq!(info, ValueInfo { kind: 1, bytes: 6 });
        let mut buf = [0xff; 8];
        assert_eq!(
            key.query_wide("", Some(&mut buf[..5])),
            Err(QueryError::MoreData(info))
        );
        assert_eq!(buf, [0xff; 8]);
        key.query_wide("", Some(&mut buf)).unwrap();
        assert_eq!(buf, [0x3c, 0xd8, 0x0d, 0xdf, 0, 0, 255, 255]);
        assert_eq!(key.query_wide("N", Some(&mut buf)).unwrap().kind, 11);
        assert_eq!(buf, 256u64.to_le_bytes());
        assert_eq!(
            key.query_wide("b", Some(&mut [])).unwrap(),
            ValueInfo { kind: 3, bytes: 0 }
        );
        assert_eq!(
            key.query_wide("x", None),
            Err(QueryError::Registry(Error::NotFound))
        );
        let v = registry
            .open_key(Hive::LocalMachine, r"Software\Prism")
            .unwrap();
        assert_eq!(v.mapping(), Mapping::VirtualReadOnly);
        assert_eq!(
            v.query_wide("RegistryFormat", Some(&mut buf)).unwrap().kind,
            4
        );
        assert_eq!(&buf[..4], &1u32.to_le_bytes());
        assert!(matches!(
            registry.open_key(Hive::LocalMachine, "Software"),
            Err(Error::Unsupported)
        ));
    }
}
