use crate::{icons::Icon, theme::Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Directory,
    Link,
    Executable,
    File,
}

pub fn classify(kind: Kind, name: &str) -> (Role, Icon) {
    match kind {
        Kind::Directory => return (Role::Directory, Icon::Folder),
        Kind::Link => return (Role::Link, Icon::File),
        Kind::Executable => return (Role::Executable, Icon::Executable),
        Kind::File => {}
    }
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    let is = |values: &[&str]| values.iter().any(|value| ext.eq_ignore_ascii_case(value));
    if is(&["elf", "sunapp"]) {
        (Role::Executable, Icon::Executable)
    } else if is(&["tar", "gz", "bz2", "xz", "zip", "7z", "rar", "zst", "tgz"]) {
        (Role::Archive, Icon::Archive)
    } else if is(&[
        "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "tga", "ico",
    ]) {
        (Role::Media, Icon::Image)
    } else if is(&["mp3", "wav", "flac", "ogg", "m4a", "opus"]) {
        (Role::Audio, Icon::Audio)
    } else if is(&["mp4", "webm", "avi", "mov", "mkv"]) {
        (Role::Video, Icon::Video)
    } else if is(&["rs"]) {
        (Role::Source, Icon::Rust)
    } else if is(&["sh", "bash", "py", "js", "ts", "c", "cpp", "h", "go", "lua"]) {
        (Role::Source, Icon::File)
    } else if is(&["json", "toml", "yaml", "yml", "ini", "conf", "cfg", "xml"]) {
        (Role::Accent, Icon::File)
    } else if is(&["pdf", "txt", "md", "doc", "docx", "odt"]) {
        (Role::Primary, Icon::Document)
    } else {
        (Role::Primary, Icon::File)
    }
}
