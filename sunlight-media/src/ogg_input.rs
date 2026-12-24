//! Bounded page and packet transport for a single logical Ogg stream.

use alloc::vec::Vec;

use crate::{decoder::WavSource, MediaError, MediaErrorKind};

const HEADER_BYTES: usize = 27;
const MAX_SEGMENTS: usize = 255;
const MAX_PACKET_BYTES: usize = 2 * 1024 * 1024;

fn malformed() -> MediaError {
    MediaError::new(MediaErrorKind::MalformedMedia, 9)
}

fn chained() -> MediaError {
    MediaError::new(MediaErrorKind::UnsupportedContainer, 2)
}

fn allocation() -> MediaError {
    MediaError::new(MediaErrorKind::Allocation, 3)
}

struct Page {
    header: [u8; HEADER_BYTES],
    lace: [u8; MAX_SEGMENTS],
    body: usize,
    end: usize,
}

impl Page {
    fn read(source: &mut impl WavSource, offset: usize) -> Result<Self, MediaError> {
        if source.len().saturating_sub(offset) < HEADER_BYTES {
            return Err(malformed());
        }
        let mut header = [0; HEADER_BYTES];
        source.read_at(offset, &mut header)?;
        if &header[..4] != b"OggS" || header[4] != 0 || header[5] & !7 != 0 {
            return Err(malformed());
        }
        let mut lace = [0; MAX_SEGMENTS];
        let count = usize::from(header[26]);
        let table = offset + HEADER_BYTES;
        let body = table
            .checked_add(count)
            .filter(|end| *end <= source.len())
            .ok_or_else(malformed)?;
        source.read_at(table, &mut lace[..count])?;
        let bytes: usize = lace[..count]
            .iter()
            .map(|&segment| usize::from(segment))
            .sum();
        let end = body
            .checked_add(bytes)
            .filter(|end| *end <= source.len())
            .ok_or_else(malformed)?;
        Ok(Self {
            header,
            lace,
            body,
            end,
        })
    }

    fn flags(&self) -> u8 {
        self.header[5]
    }

    fn granule(&self) -> u64 {
        u64::from_le_bytes(self.header[6..14].try_into().unwrap())
    }

    fn segments(&self) -> &[u8] {
        &self.lace[..usize::from(self.header[26])]
    }

    fn verify_crc(&self, body: &[u8]) -> Result<(), MediaError> {
        let mut header = self.header;
        let expected = u32::from_le_bytes(header[22..26].try_into().unwrap());
        header[22..26].fill(0);
        let actual = header
            .iter()
            .chain(self.segments())
            .chain(body)
            .fold(0u32, |crc, &byte| {
                let index = ((crc >> 24) as u8 ^ byte) as usize;
                (crc << 8) ^ CRC_TABLE[index]
            });
        if actual != expected {
            return Err(malformed());
        }
        Ok(())
    }
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut entry = 0;
    while entry < table.len() {
        let mut value = (entry as u32) << 24;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 0x8000_0000 != 0 {
                (value << 1) ^ 0x04c1_1db7
            } else {
                value << 1
            };
            bit += 1;
        }
        table[entry] = value;
        entry += 1;
    }
    table
};

pub(crate) fn validate_vorbis_signature(source: &mut impl WavSource) -> Result<(), MediaError> {
    let mut magic = [0; 4];
    if source.len() < 35 {
        return Err(MediaError::new(MediaErrorKind::UnsupportedContainer, 1));
    }
    source.read_at(0, &mut magic)?;
    if &magic != b"OggS" {
        return Err(MediaError::new(MediaErrorKind::UnsupportedContainer, 1));
    }
    let page = Page::read(source, 0)?;
    let mut signature = [0; 7];
    if page.segments().first().is_some_and(|&segment| segment >= 7) {
        source.read_at(page.body, &mut signature)?;
    }
    if &signature != b"\x01vorbis" {
        return Err(MediaError::new(MediaErrorKind::UnsupportedCodec, 1));
    }
    Ok(())
}

pub(crate) fn inspect(source: &mut impl WavSource) -> Result<u64, MediaError> {
    let mut offset = 0;
    let mut serial = None;
    let mut sequence = 0u32;
    let mut continued = false;
    let mut packet_size = 0;
    while offset < source.len() {
        let page = Page::read(source, offset)?;
        let page_serial = u32::from_le_bytes(page.header[14..18].try_into().unwrap());
        if serial.is_some_and(|serial| serial != page_serial)
            || (offset != 0 && page.flags() & 2 != 0)
        {
            return Err(chained());
        }
        if (offset == 0 && page.flags() & 3 != 2)
            || (page.flags() & 1 != 0) != continued
            || u32::from_le_bytes(page.header[18..22].try_into().unwrap()) != sequence
        {
            return Err(malformed());
        }
        serial = Some(page_serial);
        sequence = sequence.wrapping_add(1);
        for &segment in page.segments() {
            packet_size += usize::from(segment);
            if packet_size > MAX_PACKET_BYTES {
                return Err(MediaError::new(MediaErrorKind::SourceTooLarge, 3));
            }
            continued = segment == 255;
            if !continued {
                packet_size = 0;
            }
        }
        if page.flags() & 4 != 0 {
            if page.end != source.len() {
                return Err(chained());
            }
            if continued || page.granule() == u64::MAX {
                return Err(malformed());
            }
            return Ok(page.granule());
        }
        offset = page.end;
    }
    Err(malformed())
}

pub(crate) struct Packet<'a> {
    pub bytes: &'a [u8],
    pub granule: u64,
    pub last_in_page: bool,
    pub last_in_stream: bool,
}

pub(crate) struct Packets<S> {
    pub source: S,
    offset: usize,
    page: Option<Page>,
    body: Vec<u8>,
    packet: Vec<u8>,
    segment: usize,
    cursor: usize,
}

impl<S: WavSource> Packets<S> {
    pub(crate) fn new(source: S) -> Self {
        Self {
            source,
            offset: 0,
            page: None,
            body: Vec::new(),
            packet: Vec::new(),
            segment: 0,
            cursor: 0,
        }
    }

    pub(crate) fn restart_offset(&self) -> usize {
        self.offset
    }

    pub(crate) fn restart(&mut self, offset: usize) {
        self.offset = offset;
        self.page = None;
        self.packet = Vec::new();
    }

    pub(crate) fn next(&mut self) -> Result<Option<Packet<'_>>, MediaError> {
        self.packet.clear();
        loop {
            if self
                .page
                .as_ref()
                .is_none_or(|page| self.segment == page.segments().len())
            {
                if self.offset == self.source.len() {
                    return if self.packet.is_empty() {
                        Ok(None)
                    } else {
                        Err(malformed())
                    };
                }
                let page = Page::read(&mut self.source, self.offset)?;
                let count = page.end - page.body;
                self.body.clear();
                self.body
                    .try_reserve_exact(count)
                    .map_err(|_| allocation())?;
                self.body.resize(count, 0);
                self.source.read_at(page.body, &mut self.body)?;
                page.verify_crc(&self.body)?;
                self.offset = page.end;
                self.segment = 0;
                self.cursor = 0;
                self.page = Some(page);
            }
            let page = self.page.as_ref().unwrap();
            let segments = page.segments();
            let Some(&segment) = segments.get(self.segment) else {
                continue;
            };
            let count = usize::from(segment);
            if self.packet.len() + count > MAX_PACKET_BYTES {
                return Err(MediaError::new(MediaErrorKind::SourceTooLarge, 3));
            }
            let needed = self.packet.len() + count;
            if needed > self.packet.capacity() {
                let capacity = (self.packet.capacity() * 2)
                    .max(needed)
                    .min(MAX_PACKET_BYTES);
                self.packet
                    .try_reserve_exact(capacity - self.packet.len())
                    .map_err(|_| allocation())?;
            }
            self.packet
                .extend_from_slice(&self.body[self.cursor..self.cursor + count]);
            self.cursor += count;
            self.segment += 1;
            if count != 255 {
                let last_in_page = segments[self.segment..]
                    .iter()
                    .all(|&segment| segment == 255);
                return Ok(Some(Packet {
                    bytes: &self.packet,
                    granule: page.granule(),
                    last_in_page,
                    last_in_stream: last_in_page && page.flags() & 4 != 0,
                }));
            }
        }
    }
}
