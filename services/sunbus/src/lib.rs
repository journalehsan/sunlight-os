#![no_std]
//! Version one invalidations. Subscribe also drains the latest pending revision.
mod trace;
use sunlight_ipc::{
    account_session::SessionRef,
    bus_peer::{self as auth, Peer},
    ipc_call_timeout, nameserver_lookup_timeout, sunbus_topic, CapabilityToken, IpcMsg,
    SunBusMsg as M,
};

#[repr(u64)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Layout = sunbus_topic("keyboard.layout.changed"),
    Configuration = sunbus_topic("keyboard.configuration.changed"),
}
pub const TOPICS: [Topic; 2] = [Topic::Layout, Topic::Configuration];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub topic: Topic,
    pub session: SessionRef,
    pub revision: u64,
}
impl Event {
    fn encode(self, label: u64) -> IpcMsg {
        IpcMsg::with_label(label)
            .word(0, self.topic as u64)
            .word(1, self.session.id)
            .word(2, self.session.epoch)
            .word(3, self.revision)
    }
    fn decode(m: &IpcMsg) -> Option<Self> {
        if m.word_count != 4 || m.cap_count != 0 || m.words[1..4].contains(&0) {
            return None;
        }
        Some(Self {
            topic: TOPICS.into_iter().find(|t| *t as u64 == m.words[0])?,
            session: SessionRef {
                id: m.words[1],
                epoch: m.words[2],
            },
            revision: m.words[3],
        })
    }
}

#[derive(Clone, Copy)]
struct Slot {
    peer: Peer,
    topic: Topic,
    pending: Option<Event>,
}
pub const LIMIT: usize = 64;
pub struct Broker([Option<Slot>; LIMIT]);
impl Default for Broker {
    fn default() -> Self {
        Self([None; LIMIT])
    }
}
impl Broker {
    pub fn retain(&mut self, mut live: impl FnMut(Peer) -> bool) {
        for slot in &mut self.0 {
            if slot.is_some_and(|s| !live(s.peer)) {
                *slot = None
            }
        }
    }
    pub fn handle(
        &mut self,
        peer: Peer,
        m: IpcMsg,
        active: impl FnOnce(SessionRef) -> bool,
    ) -> IpcMsg {
        let error = IpcMsg::with_label(M::ERROR);
        let ack = IpcMsg::with_label(M::ACK);
        if m.cap_count != 0 {
            return error;
        }
        if m.label == M::PUBLISH {
            let Some(event) = Event::decode(&m) else {
                return error;
            };
            if peer.role != auth::KEYBOARD || !active(event.session) {
                return error;
            }
            let mut count = 0;
            for slot in self.0.iter_mut().flatten() {
                if slot.topic == event.topic
                    && (slot.peer.role == auth::DISPLAY || slot.peer.session == event.session)
                {
                    slot.pending = Some(event);
                    count += 1;
                }
            }
            return ack.word(0, count);
        }
        if !matches!(peer.role, auth::DISPLAY | auth::PANEL | auth::SHELL)
            || m.word_count != 1
            || !matches!(m.label, M::SUBSCRIBE | M::UNSUBSCRIBE)
        {
            return error;
        }
        let Some(topic) = TOPICS.into_iter().find(|t| *t as u64 == m.words[0]) else {
            return error;
        };
        if let Some(slot) = self
            .0
            .iter_mut()
            .find(|s| s.is_some_and(|s| s.peer == peer && s.topic == topic))
        {
            if m.label == M::UNSUBSCRIBE {
                *slot = None;
                return ack;
            }
            return slot
                .as_mut()
                .unwrap()
                .pending
                .take()
                .map_or(ack, |event| event.encode(M::EVENT));
        }
        if m.label == M::UNSUBSCRIBE {
            return ack;
        }
        let Some(slot) = self.0.iter_mut().find(|s| s.is_none()) else {
            return error;
        };
        *slot = Some(Slot {
            peer,
            topic,
            pending: None,
        });
        ack.word(0, 1)
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Joined,
    Quiet,
    Changed(Event),
}
#[derive(Default)]
pub struct Client(Option<CapabilityToken>);
impl Client {
    fn request(&mut self, msg: IpcMsg) -> Option<IpcMsg> {
        let bus = match self.0 {
            Some(bus) => bus,
            None => nameserver_lookup_timeout(M::ENDPOINT, 5)?,
        };
        let reply = ipc_call_timeout(bus, msg, 5).ok().or_else(|| {
            // Retry only across a new capability, never replay on the same endpoint.
            let new_bus = nameserver_lookup_timeout(M::ENDPOINT, 5)?;
            if new_bus == bus {
                return None;
            }
            self.0 = Some(new_bus);
            ipc_call_timeout(new_bus, msg, 5).ok()
        });
        self.0 = reply.map(|_| self.0.unwrap_or(bus));
        reply
    }
    pub fn subscribe(&mut self, topic: Topic) -> Option<Change> {
        let start = trace::clock();
        let r = self.request(IpcMsg::with_label(M::SUBSCRIBE).word(0, topic as u64))?;
        if r.label == M::EVENT {
            trace::record("event", r.words[3], start);
        }
        if r.label == M::ACK && r.word_count == 1 {
            trace::record("join", 0, start);
        }
        match (r.label, r.word_count) {
            (M::ACK, 1) if r.words[0] == 1 => Some(Change::Joined),
            (M::ACK, 0) => Some(Change::Quiet),
            (M::EVENT, 4) => Event::decode(&r)
                .filter(|e| e.topic == topic)
                .map(Change::Changed),
            _ => None,
        }
    }
    pub fn unsubscribe(&mut self, topic: Topic) -> bool {
        let start = trace::clock();
        let ok = self
            .request(IpcMsg::with_label(M::UNSUBSCRIBE).word(0, topic as u64))
            .is_some_and(|r| r.label == M::ACK);
        if ok {
            trace::record("leave", 0, start)
        }
        ok
    }
    pub fn publish(&mut self, event: Event) -> Option<u64> {
        let start = trace::clock();
        let r = self.request(event.encode(M::PUBLISH))?;
        if r.label == M::ACK {
            trace::record("publish", event.revision, start)
        }
        (r.label == M::ACK && r.word_count == 1).then_some(r.words[0])
    }
}
#[cfg(test)]
mod tests;
