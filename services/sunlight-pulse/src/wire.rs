use alloc::vec::Vec;

pub const HEADER_BYTES: usize = 20;
pub const MAX_FRAME: usize = 64 * 1024;
pub const CONTROL: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

pub struct Header {
    pub bytes: usize,
    pub channel: u32,
}

impl Header {
    pub fn parse(raw: &[u8; HEADER_BYTES]) -> Result<Self, Malformed> {
        let bytes = u32::from_be_bytes(raw[..4].try_into().unwrap()) as usize;
        let channel = u32::from_be_bytes(raw[4..8].try_into().unwrap());
        // Accept inline control and PCM with relative seek zero only.
        if !(1..=MAX_FRAME).contains(&bytes) || raw[8..].iter().any(|&byte| byte != 0) {
            return Err(Malformed);
        }
        Ok(Self { bytes, channel })
    }
}

pub(crate) struct ReadTags<'a>(pub &'a [u8]);

impl<'a> ReadTags<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        let (value, tail) = self.0.split_at_checked(n).ok_or(Malformed)?;
        self.0 = tail;
        Ok(value)
    }

    pub fn tag(&mut self, tag: u8) -> Result<(), Malformed> {
        if self.take(1)? == [tag] {
            Ok(())
        } else {
            Err(Malformed)
        }
    }

    pub fn u32(&mut self) -> Result<u32, Malformed> {
        self.tag(b'L')?;
        self.raw_u32()
    }

    fn raw_u32(&mut self) -> Result<u32, Malformed> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn bool(&mut self) -> Result<bool, Malformed> {
        match self.take(1)?[0] {
            b'0' => Ok(false),
            b'1' => Ok(true),
            _ => Err(Malformed),
        }
    }

    pub fn string(&mut self) -> Result<Option<&'a str>, Malformed> {
        if self.0.first() == Some(&b'N') {
            self.take(1)?;
            return Ok(None);
        }
        self.tag(b't')?;
        let n = self.0.iter().position(|&b| b == 0).ok_or(Malformed)?;
        let value = self.take(n + 1)?;
        Ok(Some(
            core::str::from_utf8(&value[..n]).map_err(|_| Malformed)?,
        ))
    }

    pub fn arbitrary(&mut self, len: usize) -> Result<&'a [u8], Malformed> {
        self.tag(b'x')?;
        if self.raw_u32()? as usize != len {
            return Err(Malformed);
        }
        self.take(len)
    }

    pub fn properties(&mut self) -> Result<(), Malformed> {
        self.tag(b'P')?;
        for _ in 0..128 {
            let Some(key) = self.string()? else {
                return Ok(());
            };
            if key.is_empty() || !key.is_ascii() {
                return Err(Malformed);
            }
            let len = self.u32()? as usize;
            self.arbitrary(len)?;
        }
        Err(Malformed)
    }

    pub fn spec(&mut self) -> Result<&'a [u8], Malformed> {
        self.tag(b'a')?;
        self.take(6)
    }

    pub fn map(&mut self) -> Result<&'a [u8], Malformed> {
        self.tag(b'm')?;
        let n = self.take(1)?[0];
        self.take(n.into())
    }

    pub fn volume(&mut self) -> Result<&'a [u8], Malformed> {
        self.tag(b'v')?;
        let n = self.take(1)?[0];
        self.take(usize::from(n) * 4)
    }

    pub fn u8(&mut self) -> Result<u8, Malformed> {
        self.tag(b'B')?;
        Ok(self.take(1)?[0])
    }

    pub fn end(&self) -> Result<(), Malformed> {
        self.0.is_empty().then_some(()).ok_or(Malformed)
    }
}

pub(crate) struct Tags(pub Vec<u8>);

impl Tags {
    pub fn command(command: u32, tag: u32) -> Self {
        let mut frame = Self(alloc::vec![0; HEADER_BYTES]);
        frame.0[4..8].copy_from_slice(&CONTROL.to_be_bytes());
        frame.u32(command);
        frame.u32(tag);
        frame
    }

    pub fn finish(mut self) -> Vec<u8> {
        let bytes = (self.0.len() - HEADER_BYTES) as u32;
        self.0[..4].copy_from_slice(&bytes.to_be_bytes());
        self.0
    }

    pub fn u32(&mut self, value: u32) {
        self.0.push(b'L');
        self.0.extend_from_slice(&value.to_be_bytes());
    }

    pub fn tagged_u64(&mut self, tag: u8, value: u64) {
        self.0.push(tag);
        self.0.extend_from_slice(&value.to_be_bytes());
    }

    pub fn string(&mut self, value: Option<&str>) {
        if let Some(value) = value {
            self.0.push(b't');
            self.0.extend_from_slice(value.as_bytes());
            self.0.push(0);
        } else {
            self.0.push(b'N');
        }
    }

    pub fn bool(&mut self, value: bool) {
        self.0.push(if value { b'1' } else { b'0' });
    }

    pub fn spec(&mut self) {
        self.0.push(b'a');
        self.0.extend_from_slice(&crate::PCM_SPEC);
    }

    pub fn map(&mut self) {
        self.0.extend_from_slice(b"m\x02\x01\x02");
    }

    pub fn volume(&mut self, value: u32) {
        self.0.extend_from_slice(b"v\x02");
        for _ in 0..2 {
            self.0.extend_from_slice(&value.to_be_bytes());
        }
    }

    pub fn format(&mut self) {
        self.0.extend_from_slice(b"fB\x01PN");
    }
}
