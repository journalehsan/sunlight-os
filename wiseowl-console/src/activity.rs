//! Public milestones only. Never store prompt text or raw service diagnostics here.
use crate::{transport::WiseOwlConversationUiResponse as Reply, ui::FONT_UI_SMALL};
use alloc::vec::Vec;
use sunlight_ui::{Canvas, Rect, Theme, VecText};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Submitted,
    Accepted,
    Grounded,
    Synthesized,
    NoSource,
    Completed,
    Action,
    InputRequired,
    Cancelled,
    Failed,
}
impl Stage {
    fn label(self) -> &'static str {
        match self {
            Self::Submitted => "Waiting for Brain…",
            Self::Accepted => "Request accepted",
            Self::Synthesized => "Structured response · Evidence verified",
            Self::Grounded => "Response complete · Source attached",
            Self::NoSource => "No relevant source",
            Self::Completed => "Response complete",
            Self::Action => "Action in progress",
            Self::InputRequired => "Input required",
            Self::Cancelled => "Cancelled",
            Self::Failed => "Request failed",
        }
    }
}
#[derive(Default)]
pub struct Activity {
    start: u64,
    events: Vec<(Stage, u64)>,
    pub expanded: bool,
}
impl Activity {
    pub fn begin(&mut self, now: u64) {
        self.start = now;
        self.events.clear();
        self.events.push((Stage::Submitted, 0));
    }
    pub fn observe(&mut self, r: &Reply, now: u64) {
        let stage = match r {
            Reply::Accepted { .. } => Stage::Accepted,
            Reply::AssistantGrounded { .. } => Stage::Grounded,
            Reply::AssistantWithEvidence { mode, citations, .. } => match mode {
                wiseowl_brain::protocol::ConsoleEvidenceMode::IndependentSynthesis => Stage::Synthesized,
                _ if !citations.is_empty() => Stage::Grounded,
                _ => Stage::Completed,
            },
            Reply::NoRelevantSource { .. } => Stage::NoSource,
            Reply::AssistantText { .. } | Reply::ActionReady { .. } => Stage::Completed,
            Reply::ActionProgress { .. } => Stage::Action,
            Reply::ClarificationRequired { .. } | Reply::ConfirmationRequired { .. } => {
                Stage::InputRequired
            }
            Reply::Cancelled { .. } => Stage::Cancelled,
            Reply::ActionFailed { .. }
            | Reply::Rejected { .. }
            | Reply::SessionInvalidated
            | Reply::Unavailable => Stage::Failed,
        };
        if self.events.len() == 16 {
            self.events.remove(0);
        }
        self.events.push((stage, now.saturating_sub(self.start)));
    }
    pub fn height(&self) -> u32 {
        if self.expanded {
            self.events.len().clamp(1, 5) as u32 * 26
        } else {
            26
        }
    }
    pub fn draw(&self, c: &mut Canvas, t: &Theme, r: Rect, full: bool) {
        let count = if full || self.expanded {
            r.h as usize / 26
        } else {
            1
        };
        if self.events.is_empty() {
            FONT_UI_SMALL.draw(c, "No activity yet", r.x + 8, r.y + 4, t.text_dim);
            return;
        }
        for (i, (stage, ms)) in self.events[self.events.len().saturating_sub(count)..]
            .iter()
            .enumerate()
        {
            let y = r.y + 26 * i as i32;
            let ink = if *stage == Stage::Failed {
                t.danger
            } else {
                t.accent
            };
            c.fill_rounded_rect(Rect::new(r.x + 6, y + 10, 6, 6), 3, ink);
            FONT_UI_SMALL.draw_vcenter(c, stage.label(), r.x + 20, y, 26, t.text_dim);
            if r.w > 370 {
                let time = alloc::format!("{} ms", ms);
                FONT_UI_SMALL.draw_vcenter(c, &time, r.right() - 96, y, 26, t.text_dim);
            }
        }
    }
}
