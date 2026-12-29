//! Explicit SunJS fixture turns only. No script evaluation on navigation.
use super::*;
use rappid_rabbit::{
    document_canvas::RABBIT_FONTS,
    dom_fixture::{FixtureSession, MediaEvent, MediaObservation},
};

impl Element {
    pub(super) fn observation(&self, state: &DocumentRenderState, node: usize) -> MediaObservation {
        let s = self.player.snapshot();
        let (width, height) = s.picture.as_ref().map_or((0, 0), |p| p.dimensions());
        MediaObservation {
            document_id: state.document_id,
            dom_revision: state.dom_revision,
            node,
            playing: s.state == State::Playing,
            ended: s.state == State::Ended,
            duration_ms: s.duration_ms,
            position_ms: s.position_ms,
            width,
            height,
        }
    }
}
impl Videos {
    pub(super) fn poll_fixture(
        &mut self,
        state: &mut DocumentRenderState,
        session: &mut FixtureSession,
    ) -> sunlight_js::JsResult<()> {
        use MediaEvent::*;
        if !self
            .version
            .is_some_and(|(doc, rev, _)| doc == state.document_id && rev == state.dom_revision)
        {
            return Err(sunlight_js::Error::new(
                sunlight_js::ErrorKind::Type,
                "stale video registry",
            ));
        }
        let previous: Vec<_> = self
            .elements
            .iter()
            .map(|(&id, e)| {
                (
                    id,
                    e.player.snapshot().state,
                    e.player.snapshot().position_ms,
                )
            })
            .collect();
        if !self.poll() {
            return Ok(());
        }
        let mut events = Vec::new();
        for (id, before, ms) in previous {
            let e = &self.elements[&id];
            let after = e.player.snapshot().state;
            let info = e.observation(state, id);
            if before == State::Loading && info.width > 0 {
                events.push((info, LoadedMetadata))
            }
            if before != after {
                match after {
                    State::Playing => {
                        events.push((info, Play));
                        events.push((info, Playing));
                    }
                    State::Paused => events.push((info, Pause)),
                    State::Ended => {
                        events.push((info, TimeUpdate));
                        events.push((info, Ended));
                    }
                    State::Error => events.push((info, Error)),
                    _ => {}
                }
            } else if info.playing && info.position_ms / 250 != ms / 250 {
                events.push((info, TimeUpdate));
            }
        }
        for (info, event) in events {
            session.media_event(state, info, event, &RABBIT_FONTS)?
        }
        Ok(())
    }
}
