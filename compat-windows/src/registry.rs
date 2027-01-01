//! Registry state held by a trusted owner. No guest-supplied identity or paths
//! enter the persistence interface. Native transport is not yet available.
pub mod view;
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
};
#[cfg(target_os = "linux")]
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", derive(Serialize, Deserialize))]
pub enum Value {
    Sz(String),
    Dword(u32),
    Qword(u64),
    Binary(alloc::vec::Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mapping {
    Private,
    VirtualReadOnly,
    Unsupported,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Denied,
    Invalid,
    NotFound,
    TooLarge,
    Unsupported,
}

type Values = BTreeMap<String, Value>;
#[derive(Clone, Default)]
#[cfg_attr(target_os = "linux", derive(Serialize, Deserialize))]
pub struct Registry {
    keys: BTreeMap<String, Values>,
}

fn key_name(path: &str) -> Result<String, Error> {
    if path.len() > 512
        || path.split('\\').any(|p| {
            matches!(p, "" | "." | "..") || p.contains('/') || p.chars().any(char::is_control)
        })
    {
        return Err(Error::Invalid);
    }
    Ok(path.to_ascii_lowercase())
}

fn value_name(name: &str) -> Result<String, Error> {
    if name.len() > 256 || name.chars().any(char::is_control) {
        return Err(Error::Invalid);
    }
    Ok(name.to_ascii_lowercase())
}

pub fn mapping(hive: Hive, key: &str) -> Result<Mapping, Error> {
    let key = key_name(key)?;
    Ok(match hive {
        Hive::CurrentUser if key == "software" || key.starts_with("software\\") => Mapping::Private,
        Hive::LocalMachine if key == "software\\prism" => Mapping::VirtualReadOnly,
        _ => Mapping::Unsupported,
    })
}

fn writable(hive: Hive, key: &str) -> Result<String, Error> {
    match mapping(hive, key)? {
        Mapping::Private => key_name(key),
        Mapping::VirtualReadOnly => Err(Error::Denied),
        Mapping::Unsupported => Err(Error::Unsupported),
    }
}

impl Registry {
    pub fn create(&mut self, hive: Hive, key: &str) -> Result<(), Error> {
        let name = writable(hive, key)?;
        let parents = name
            .match_indices('\\')
            .map(|(i, _)| &name[..i])
            .chain(core::iter::once(name.as_str()));
        if self.keys.len()
            + parents
                .clone()
                .filter(|p| !self.keys.contains_key(*p))
                .count()
            > 256
        {
            return Err(Error::TooLarge);
        }
        for path in parents {
            self.keys.entry(path.to_string()).or_default();
        }
        Ok(())
    }
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.keys.keys().map(String::as_str)
    }
    pub fn values(&self, hive: Hive, key: &str) -> Result<Values, Error> {
        match mapping(hive, key)? {
            Mapping::VirtualReadOnly => Ok(BTreeMap::from([(
                "registryformat".to_string(),
                Value::Dword(1),
            )])),
            Mapping::Private => self
                .keys
                .get(&key_name(key)?)
                .cloned()
                .ok_or(Error::NotFound),
            Mapping::Unsupported => Err(Error::Unsupported),
        }
    }
    pub fn query(&self, hive: Hive, key: &str, name: &str) -> Result<Value, Error> {
        self.values(hive, key)?
            .remove(&value_name(name)?)
            .ok_or(Error::NotFound)
    }
    pub fn set(&mut self, hive: Hive, key: &str, name: &str, value: Value) -> Result<(), Error> {
        let path = writable(hive, key)?;
        let name = value_name(name)?;
        match &value {
            Value::Sz(s) if s.contains('\0') => return Err(Error::Invalid),
            Value::Sz(s) if s.len() > 4096 => return Err(Error::TooLarge),
            Value::Binary(b) if b.len() > 4096 => return Err(Error::TooLarge),
            _ => {}
        }
        let values = self.keys.get_mut(&path).ok_or(Error::NotFound)?;
        if values.len() >= 64 && !values.contains_key(&name) {
            return Err(Error::TooLarge);
        }
        values.insert(name, value);
        Ok(())
    }
    pub fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), Error> {
        self.keys
            .get_mut(&writable(hive, key)?)
            .ok_or(Error::NotFound)?
            .remove(&value_name(name)?)
            .ok_or(Error::NotFound)?;
        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub mod hosted {
    use super::*;
    use sunlight_state_storage::{
        sdk::{ServiceState, StateFile},
        StoreError,
    };

    /// One object per authenticated service scope. The service owner must
    /// derive that scope from the caller before handing out a StateFile.
    pub struct Session {
        file: StateFile,
        snapshot: Registry,
    }
    impl Session {
        pub fn open(scope: &ServiceState) -> Result<Self, StoreError> {
            let file = scope.open_or_create("prism/registry-v1.json")?;
            let data = file.read()?;
            if data.revision != file.revision() {
                return Err(StoreError::RevisionConflict {
                    expected: file.revision(),
                    current: data.revision,
                });
            }
            let snapshot = if data.bytes.is_empty() {
                Registry::default()
            } else {
                serde_json::from_slice(&data.bytes).map_err(|_| StoreError::Corrupt)?
            };
            Ok(Self { file, snapshot })
        }
        pub fn snapshot(&self) -> &Registry {
            &self.snapshot
        }
        pub fn edit(
            &mut self,
            change: impl FnOnce(&mut Registry) -> Result<(), Error>,
        ) -> Result<(), StoreError> {
            let mut next = self.snapshot.clone();
            change(&mut next).map_err(|e| match e {
                Error::Denied => StoreError::PermissionDenied,
                Error::NotFound => StoreError::NotFound,
                Error::TooLarge => StoreError::LimitExceeded("registry quota".into()),
                _ => StoreError::InvalidInput("unsupported registry operation".into()),
            })?;
            let data = serde_json::to_vec(&next).map_err(|_| StoreError::Corrupt)?;
            self.file.replace(&data)?;
            self.snapshot = next;
            Ok(())
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{hosted::Session, Hive::*, *};
    use sunlight_state_storage::{sdk::ServiceState, Caller, HostConfig, StateStore, StoreError};
    const KEY: &str = r"Software\Example";
    #[test]
    fn typed_private_and_read_only() {
        let mut r = Registry::default();
        r.create(CurrentUser, KEY).unwrap();
        assert_eq!(r.keys().count(), 2);
        for value in [
            Value::Dword(42),
            Value::Qword(u64::MAX),
            Value::Sz("سلام".into()),
            Value::Binary(alloc::vec![0, 255]),
        ] {
            r.set(CurrentUser, KEY, "", value.clone()).unwrap();
            assert_eq!(r.query(CurrentUser, r"software\EXAMPLE", ""), Ok(value));
        }
        r.delete(CurrentUser, KEY, "").unwrap();
        assert_eq!(r.query(CurrentUser, KEY, ""), Err(Error::NotFound));
        assert_eq!(
            r.query(LocalMachine, r"Software\Prism", "RegistryFormat"),
            Ok(Value::Dword(1))
        );
        assert_eq!(
            r.set(LocalMachine, r"Software\Prism", "x", Value::Dword(1)),
            Err(Error::Denied)
        );
        assert_eq!(r.create(LocalMachine, KEY), Err(Error::Unsupported));
        assert_eq!(r.create(CurrentUser, r"Software\..\x"), Err(Error::Invalid));
        assert_eq!(
            r.set(CurrentUser, KEY, "x", Value::Sz("a\0b".into())),
            Err(Error::Invalid)
        );
    }

    #[test]
    fn restart_scope_and_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = HostConfig::for_service(dir.path(), "prism-a");
        config.allowed_services.insert("prism-b".into());
        let open = |name: &str| {
            let store = StateStore::open(config.clone()).unwrap();
            ServiceState::acquire(&store, Caller::registered(name)).unwrap()
        };
        {
            let a = open("prism-a");
            let mut writer = Session::open(&a).unwrap();
            let mut stale = Session::open(&a).unwrap();
            writer
                .edit(|r| {
                    r.create(CurrentUser, KEY)?;
                    r.set(CurrentUser, KEY, "Size", Value::Dword(7))
                })
                .unwrap();
            assert!(matches!(
                stale.edit(|r| r.create(CurrentUser, KEY)),
                Err(StoreError::RevisionConflict { .. })
            ));
            assert_eq!(stale.snapshot().keys().count(), 0);
            assert!(writer
                .edit(|r| {
                    r.delete(CurrentUser, KEY, "size")?;
                    r.create(LocalMachine, KEY)
                })
                .is_err());
        }
        let query = |name| {
            Session::open(&open(name))
                .unwrap()
                .snapshot()
                .query(CurrentUser, KEY, "SIZE")
        };
        assert_eq!(query("prism-a"), Ok(Value::Dword(7)));
        assert_eq!(query("prism-b"), Err(Error::NotFound));
        assert!(matches!(
            Session::open(&open("unknown")),
            Err(StoreError::PermissionDenied)
        ));
    }
}
