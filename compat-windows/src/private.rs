//! Closed object vocabulary for the measured package profile.
use crate::paths::{Path, Root};
use crate::registry::{view::QueryError, Hive, Registry, Value};

#[derive(Debug, PartialEq, Eq)]
pub enum Object {
    Data,
    Temp,
}

pub fn resolve(path: &str) -> Option<Object> {
    let path = Path::default().resolve(path).ok()?;
    match (path.root(), path.relative()) {
        (Root::Data, "Data/marker.bin") => Some(Object::Data),
        (Root::Temp, "marker.bin") => Some(Object::Temp),
        _ => None,
    }
}

#[derive(Default)]
pub struct Scratch(Option<[u8; 8]>);
impl Scratch {
    pub fn replace(
        &mut self,
        path: &str,
        data: Option<[u8; 8]>,
    ) -> Result<Option<[u8; 8]>, &'static str> {
        if resolve(path) != Some(Object::Temp) {
            return Err("unauthorized");
        }
        Ok(core::mem::replace(&mut self.0, data))
    }
}

/// A closed schema. Kind and name are part of the slot definition.
/// No caller-provided key can address another package or native setting.
pub fn registry_snapshot(number: u64, sequence: u64) -> Result<Registry, crate::registry::Error> {
    let mut r = Registry::default();
    let hive = Hive::CurrentUser;
    let path = "Software\\Fixture";
    r.create(hive, path)?;
    r.set(
        hive,
        path,
        "Number",
        Value::Dword(
            number
                .try_into()
                .map_err(|_| crate::registry::Error::Invalid)?,
        ),
    )?;
    r.set(hive, path, "Sequence", Value::Qword(sequence))?;
    Ok(r)
}

pub fn check_snapshot(r: &Registry, number: u32, sequence: u64) -> bool {
    let Ok(key) = r.open_key(Hive::CurrentUser, "Software\\Fixture") else {
        return false;
    };
    let mut short = [0xaa; 3];
    let mut wide = [0; 8];
    key.entries().count() == 2
        && matches!(key.query_wide("number",Some(&mut short)),Err(QueryError::MoreData(info)) if info.kind==4 && info.bytes==4)
        && short == [0xaa; 3]
        && key
            .query_wide("Number", Some(&mut wide))
            .is_ok_and(|info| info.kind == 4 && wide[..4] == number.to_le_bytes())
        && key
            .query_wide("Sequence", Some(&mut wide))
            .is_ok_and(|info| info.kind == 11 && wide == sequence.to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_instance_and_object_grants() {
        let mut a = Scratch::default();
        let mut b = Scratch::default();
        assert_eq!(a.replace("%TEMP%/marker.bin", Some([1; 8])), Ok(None));
        assert_eq!(b.replace("T:/marker.bin", None), Ok(None));
        assert_eq!(a.replace("T:/marker.bin", None), Ok(Some([1; 8])));
        for path in [
            "C:/Program/marker.bin",
            "H:/marker.bin",
            "T:/../marker.bin",
            "D:/Other/marker.bin",
        ] {
            assert_eq!(resolve(path), None);
        }
    }
    #[test]
    fn typed_record_contract() {
        assert!(registry_snapshot(u64::MAX, 0).is_err());
        let r = registry_snapshot(51, 2).unwrap();
        assert!(check_snapshot(&r, 51, 2));
        assert!(!check_snapshot(&r, 53, 2));
    }
}

/// Resolve a candidate name. The kernel reconstructs the scope independently
/// from the sealed process. Bundle and Home selectors carry no file grant.
pub fn file_path(
    scope: sunlight_ipc::application_files::Scope,
    name: &str,
) -> Option<alloc::string::String> {
    let path = Path::default().resolve(name).ok()?;
    let mut result = alloc::string::String::new();
    scope
        .write_root(
            &mut result,
            match path.root() {
                Root::Data => false,
                Root::Temp => true,
                _ => return None,
            },
        )
        .ok()?;
    if !path.relative().is_empty() {
        result.push('/');
        result.push_str(path.relative());
    }
    (result.len() < 256 && scope.contains(&result)).then_some(result)
}

#[test]
fn scoped_files() {
    let scope = sunlight_ipc::application_files::Scope {
        uid: 1000,
        package: [4; 4],
        pid: 31,
    };
    assert_eq!(
        file_path(scope, "%APPDATA%/Config/x"),
        file_path(scope, "D:/Config/x")
    );
    assert_eq!(file_path(scope, "%TEMP%/文"), file_path(scope, "T:/文"));
    for denied in [
        "D:/../x",
        "H:/x",
        "C:/Program/x",
        "x",
        "T:/con",
        "%USERPROFILE%/a",
    ] {
        assert!(file_path(scope, denied).is_none());
    }
}
