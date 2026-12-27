//! Qualified Markdown knowledge ingestion helpers.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::error::IndexError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualificationStatus {
    Qualified,
    QualifiedWithWarnings,
    NeedsRevision,
    Rejected,
}

impl QualificationStatus {
    fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "qualified" => Some(Self::Qualified),
            "qualified_with_warnings" => Some(Self::QualifiedWithWarnings),
            "needs_revision" => Some(Self::NeedsRevision),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }

    pub fn eligible(self) -> bool {
        matches!(self, Self::Qualified | Self::QualifiedWithWarnings)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualificationEntry {
    pub document_id: String,
    pub relative_path: String,
    pub status: QualificationStatus,
}

#[derive(Debug, Clone, Default)]
pub struct QualificationManifest {
    entries: Vec<QualificationEntry>,
}

impl QualificationManifest {
    /// Parse `document_id<TAB>relative_path<TAB>status` records.
    pub fn parse(input: &str) -> Result<Self, IndexError> {
        let mut entries = Vec::new();
        for (line_no, line) in input.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            let document_id = fields.next().unwrap_or("").trim();
            let relative_path = fields.next().unwrap_or("").trim();
            let status = fields.next().unwrap_or("").trim();
            if document_id.is_empty() || relative_path.is_empty() || fields.next().is_some() {
                return Err(IndexError::InvalidValue("qualification manifest record"));
            }
            let Some(status) = QualificationStatus::parse(status) else {
                return Err(IndexError::InvalidValue("qualification manifest status"));
            };
            if entries
                .iter()
                .any(|entry: &QualificationEntry| entry.relative_path == relative_path)
            {
                return Err(IndexError::InvalidValue("duplicate qualification path"));
            }
            if line_no == usize::MAX {
                return Err(IndexError::InvalidValue("qualification manifest"));
            }
            entries.push(QualificationEntry {
                document_id: document_id.to_string(),
                relative_path: relative_path.to_string(),
                status,
            });
        }
        Ok(Self { entries })
    }

    pub fn entry_for(&self, relative_path: &str) -> Option<&QualificationEntry> {
        self.entries
            .iter()
            .find(|entry| entry.relative_path == relative_path)
    }

    pub fn entries(&self) -> &[QualificationEntry] {
        &self.entries
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnowledgeIngestionReport {
    pub documents_considered: u32,
    pub documents_accepted: u32,
    pub documents_rejected: u32,
    pub documents_unlisted: u32,
    pub chunks_generated: u32,
    pub chunks_at_token_limit: u32,
    pub documents_requiring_multiple_chunks: u32,
}

/// Filter a discovered listing using explicit qualification records.
pub fn eligible_listing(
    manifest: &QualificationManifest,
    listing: &[(String, Vec<u8>, Option<u64>)],
) -> (
    Vec<(String, Vec<u8>, Option<u64>)>,
    KnowledgeIngestionReport,
) {
    let mut accepted = Vec::new();
    let mut report = KnowledgeIngestionReport::default();
    for item in listing {
        report.documents_considered = report.documents_considered.saturating_add(1);
        match manifest.entry_for(&item.0) {
            Some(entry) if entry.status.eligible() => {
                report.documents_accepted = report.documents_accepted.saturating_add(1);
                accepted.push(item.clone());
            }
            Some(_) => {
                report.documents_rejected = report.documents_rejected.saturating_add(1);
            }
            None => {
                report.documents_unlisted = report.documents_unlisted.saturating_add(1);
            }
        }
    }
    (accepted, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicitly_qualified_paths_are_returned() {
        let manifest = QualificationManifest::parse(
            "WOK-A\ta.md\tqualified\nWOK-B\tb.md\tneeds_revision\nWOK-C\tc.md\trejected\n",
        )
        .unwrap();
        let listing = vec![
            (String::from("a.md"), b"a".to_vec(), None),
            (String::from("b.md"), b"b".to_vec(), None),
            (String::from("c.md"), b"c".to_vec(), None),
            (String::from("d.md"), b"d".to_vec(), None),
        ];
        let (eligible, report) = eligible_listing(&manifest, &listing);
        assert_eq!(eligible.len(), 1);
        assert_eq!(report.documents_accepted, 1);
        assert_eq!(report.documents_rejected, 2);
        assert_eq!(report.documents_unlisted, 1);
    }
}
