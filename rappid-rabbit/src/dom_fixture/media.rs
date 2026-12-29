//! Read-only observations for the explicit fixture bridge. A script can
//! neither open a source nor manufacture user activation through this API.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaEvent {
    LoadedMetadata,
    Play,
    Playing,
    Pause,
    TimeUpdate,
    Ended,
    Error,
}

impl MediaEvent {
    fn name(self) -> &'static str {
        match self {
            Self::LoadedMetadata => "loadedmetadata",
            Self::Play => "play",
            Self::Playing => "playing",
            Self::Pause => "pause",
            Self::TimeUpdate => "timeupdate",
            Self::Ended => "ended",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct MediaObservation {
    pub document_id: u64,
    pub dom_revision: u64,
    pub node: NodeId,
    pub playing: bool,
    pub ended: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub width: usize,
    pub height: usize,
}

pub(super) fn bind(js: &mut Context, host: &Rc<RefCell<DomHost>>, handle: Handle) -> JsResult<()> {
    let shared = host.clone();
    let can_play = js.native_function(move |_, receiver, args| {
        let mut h = shared.borrow_mut();
        let node = h.receiver(&receiver)?;
        if h.dom.tag_name(node) != Some("video") {
            return Err(type_error("video required"));
        }
        h.charge()?;
        let mime = string_argument(args.first(), &mut h)?;
        Ok(Value::string(
            if crate::resources::discovery::supported_video_type(&mime) {
                "maybe"
            } else {
                ""
            },
        ))
    })?;
    js.define_data(handle, "canPlayType", can_play, false)?;
    for key in [
        "paused",
        "ended",
        "currentTime",
        "duration",
        "videoWidth",
        "videoHeight",
    ] {
        let shared = host.clone();
        let get = js.native_function(move |_, receiver, _| {
            let mut h = shared.borrow_mut();
            let id = h.receiver(&receiver)?;
            h.charge()?;
            let s = h.media.get(&id).copied().unwrap_or_default();
            Ok(match key {
                "paused" => Value::Boolean(!s.playing),
                "ended" => Value::Boolean(s.ended),
                "currentTime" => Value::Number(s.position_ms as f64 / 1000.0),
                "duration" => Value::Number(s.duration_ms.map_or(f64::NAN, |n| n as f64 / 1000.0)),
                "videoWidth" => Value::Number(s.width as f64),
                _ => Value::Number(s.height as f64),
            })
        })?;
        js.define_accessor(handle, key, Some(get), None)?;
    }
    Ok(())
}

impl FixtureSession {
    /// Deliver only on the owning UI turn. Any intervening DOM publication
    /// invalidates queued observations, even if a node number is reused.
    pub fn media_event(
        &mut self,
        render: &mut DocumentRenderState,
        observation: MediaObservation,
        event: MediaEvent,
        measure: &dyn TextMeasurer,
    ) -> JsResult<()> {
        self.begin(render)?;
        let node = observation.node;
        if observation.document_id != render.document_id
            || observation.dom_revision != render.dom_revision
            || render.dom.tag_name(node) != Some("video")
            || !render.dom.is_connected(node)
        {
            return Err(type_error("stale media observation"));
        }
        self.host.borrow_mut().media.insert(node, observation);
        let result = self
            .js
            .host_turn(|js| emit(js, &self.host, node, event.name(), false).map(|_| ()));
        self.finish_turn(render, measure, result)
    }
}
