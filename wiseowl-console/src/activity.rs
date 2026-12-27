//! Public milestones only. Never store prompt text or raw service diagnostics here.
use crate::{transport::WiseOwlConversationUiResponse as Reply, ui::FONT_UI_SMALL};
use alloc::vec::Vec;
use sunlight_ui::{Canvas, Rect, Theme, VecText};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Submitted,
    Accepted,
    Grounded,
    Mode(wiseowl_brain::protocol::ConsoleEvidenceMode, bool),
    Thinking(wiseowl_brain::thinking::Stage),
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
            Self::Mode(mode, _) => mode.label(),
            Self::Thinking(stage) => stage.label(),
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
    pub has_explanation: bool,
}
impl Activity {
    pub fn begin(&mut self, now: u64) {
        self.start = now;
        self.events.clear();
        self.has_explanation = false;
        self.events.push((Stage::Submitted, 0));
    }
    pub fn observe(&mut self, r: &Reply, now: u64) {
        if let Reply::AssistantWithEvidence {
            activity,
            explanation,
            ..
        } = r
        {
            self.has_explanation = explanation.as_ref().is_some_and(|text| !text.is_empty());
            if !activity.is_empty() {
                use wiseowl_brain::thinking::Stage as Thinking;
                self.events.clear();
                self.events.extend(
                    activity
                        .iter()
                        .filter(|event| event.stage != Thinking::Ready)
                        .map(|event| (Stage::Thinking(event.stage), u64::from(event.elapsed_us))),
                );
                return;
            }
        }
        let stage = match r {
            Reply::Accepted { .. } => Stage::Accepted,
            Reply::AssistantGrounded { .. } => Stage::Grounded,
            Reply::AssistantWithEvidence {
                mode, citations, ..
            } => Stage::Mode(*mode, !citations.is_empty()),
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
        self.events
            .push((stage, now.saturating_sub(self.start).saturating_mul(1000)));
    }
    pub fn height(&self) -> u32 {
        if self.expanded {
            let limit = if matches!(self.events.last(), Some((Stage::Thinking(_), _))) {
                8
            } else {
                5
            };
            self.events.len().clamp(1, limit) as u32 * 26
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
        for (i, (stage, elapsed_us)) in self.events[self.events.len().saturating_sub(count)..]
            .iter()
            .enumerate()
        {
            let y = r.y + 26 * i as i32;
            let ink = if matches!(
                stage,
                Stage::Failed | Stage::Thinking(wiseowl_brain::thinking::Stage::Failed)
            ) {
                t.danger
            } else {
                t.accent
            };
            c.fill_rounded_rect(Rect::new(r.x + 6, y + 10, 6, 6), 3, ink);
            let label = if let Stage::Mode(mode, true) = stage {
                alloc::format!("{} · Source attached", mode.label())
            } else {
                stage.label().into()
            };
            FONT_UI_SMALL.draw_vcenter(c, &label, r.x + 20, y, 26, t.text_dim);
            if r.w > 370 {
                let time = if matches!(stage, Stage::Thinking(_)) && *elapsed_us < 1000 {
                    alloc::format!("{elapsed_us} µs")
                } else {
                    alloc::format!("{} ms", elapsed_us / 1000)
                };
                let inset = if self.has_explanation && !full {
                    120
                } else {
                    96
                };
                FONT_UI_SMALL.draw_vcenter(c, &time, r.right() - inset, y, 26, t.text_dim);
            }
        }
    }
}
