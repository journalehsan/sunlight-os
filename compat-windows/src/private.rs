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
