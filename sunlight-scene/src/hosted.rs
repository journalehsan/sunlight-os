//! Keep dispatching Wayland events while the desktop picker is open.
use std::process::{Child, Command, Stdio};

pub struct Picker(Child);

impl Picker {
    pub fn open() -> std::io::Result<Self> {
        Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Open MJPEG Video",
                "--file-filter=AVI | *.[aA][vV][iI]",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .map(Self)
    }

    pub fn poll(&mut self) -> Result<Option<Option<String>>, ()> {
        use std::io::Read;
        let Some(status) = self.0.try_wait().map_err(|_| ())? else {
            return Ok(None);
        };
        match status.code() {
            Some(0) => {
                let mut path = String::new();
                self.0
                    .stdout
                    .take()
                    .ok_or(())?
                    .read_to_string(&mut path)
                    .map_err(|_| ())?;
                Ok(Some(Some(path.strip_suffix('\n').ok_or(())?.into())))
            }
            Some(1) => Ok(Some(None)),
            _ => Err(()),
        }
    }
}

impl Drop for Picker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
