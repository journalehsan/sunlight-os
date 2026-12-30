use super::*;
#[test]
fn metadata() {
    let f = Object::item("/a.txt", false, 42, 0, false);
    assert_eq!(f.type_name, "FileInfo");
    assert_eq!(
        f.properties.iter().map(|p| p.name).collect::<Vec<_>>(),
        [
            "Name",
            "FullName",
            "Length",
            "LastWriteTime",
            "Attributes",
            "Extension",
            "DirectoryName",
            "PSIsContainer"
        ]
    );
    let mut errors = vec![];
    assert_eq!(f.lookup("length", &mut errors), Value::Int(42));
    assert_eq!(f.lookup("LASTWRITETIME", &mut errors), Value::DateTime(0));
    assert_eq!(f.lookup("PSIsContainer", &mut errors), Value::Bool(false));
    assert_eq!(f.to_string(), "a.txt");
    let d = Object::item("/dir", true, 0, 0, false);
    assert_eq!(d.type_name, "DirectoryInfo");
    assert_eq!(d.lookup("psiscontainer", &mut errors), Value::Bool(true));
    assert_eq!(f.lookup("absent", &mut errors), Value::Null);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].type_name, "ErrorRecord");
    assert_eq!(
        errors[0]
            .properties
            .iter()
            .map(|p| p.name)
            .collect::<Vec<_>>(),
        [
            "Exception",
            "CategoryInfo",
            "FullyQualifiedErrorId",
            "TargetObject"
        ]
    );
}
