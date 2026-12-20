#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Canvas,
    Panel,
    Accent,
    Border,
    Info,
    Media,
    Primary,
    Muted,
    Selection,
    Success,
    Warning,
    Error,
    Secondary,
    Directory,
    Executable,
    Link,
    Device,
    Archive,
    Source,
}
impl Role {
    pub const fn colors(self) -> ((u8, u8, u8), u8, u8) {
        use Role::*;
        match self {
            Canvas => ((20, 21, 24), 234, 0),
            Panel => ((33, 35, 40), 235, 0),
            Accent => ((255, 182, 56), 221, 11),
            Border => ((53, 56, 63), 237, 8),
            Info | Directory | Secondary => ((112, 201, 237), 81, 14),
            Media | Link => ((189, 154, 255), 141, 13),
            Primary => ((239, 241, 244), 255, 15),
            Muted => ((164, 172, 186), 249, 7),
            Selection => ((81, 56, 24), 58, 8),
            Success | Executable | Source => ((134, 214, 157), 113, 10),
            Warning | Device => ((255, 182, 56), 221, 11),
            Error | Archive => ((255, 148, 115), 210, 9),
        }
    }
}
