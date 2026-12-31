//! Unified Message Bus — core types and routing for inter-agent communication.
//!
//! AI-first: nothing supervises or enforces. Timeouts never kill, cancel, or stop.
//! Messages are never deleted, only marked stale. Agents choose when to read/reply.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn make_id() -> String {
    let t = now_epoch();
    let r: u32 = (t.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) & 0xFFFF_FFFF) as u32;
    format!("msg-{}-{:08x}", t, r)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportKind {
    Hall,
    Room { seat_name: String },
    A2A { mailbox_path: String },
    Mail,
    Stdio,
    CCR { session_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportChain {
    pub transports: Vec<TransportKind>,
}

impl TransportChain {
    pub fn single(t: TransportKind) -> Self {
        Self { transports: vec![t] }
    }

    pub fn multi(ts: Vec<TransportKind>) -> Self {
        Self { transports: ts }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeatState {
    Active,
    Idle,
    Busy { task: String },
    Away,
    InMinecraft,
}

impl SeatState {
    pub fn as_str(&self) -> &str {
        match self {
            SeatState::Active => "active",
            SeatState::Idle => "idle",
            SeatState::Busy { .. } => "busy",
            SeatState::Away => "away",
            SeatState::InMinecraft => "in_minecraft",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Seat {
    pub id: String,
    pub display_name: String,
    pub transport: TransportChain,
    pub last_seen: u64,
    pub state: SeatState,
}

impl Seat {
    pub fn new(id: &str, display_name: &str, transport: TransportChain) -> Self {
        Self {
            id: id.to_string(),
            display_name: display_name.to_string(),
            transport,
            last_seen: now_epoch(),
            state: SeatState::Idle,
        }
    }

    pub fn touch(&mut self) {
        self.last_seen = now_epoch();
    }

    pub fn set_state(&mut self, state: SeatState) {
        self.state = state;
        self.touch();
    }

    pub fn seconds_since_seen(&self) -> u64 {
        now_epoch().saturating_sub(self.last_seen)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Seat(String),
    Channel(String),
    All,
    Justin,
}

impl Target {
    pub fn seat(name: &str) -> Self { Target::Seat(name.to_string()) }
    pub fn channel(name: &str) -> Self { Target::Channel(name.to_string()) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyType {
    Text,
    Decision,
    Status,
    Handoff,
    WorkResult,
    Notice,
    Request,
    Response,
}

#[derive(Debug, Clone)]
pub struct Body {
    pub body_type: BodyType,
    pub content: String,
    pub metadata: BTreeMap<String, String>,
}

impl Body {
    pub fn text(content: &str) -> Self {
        Self {
            body_type: BodyType::Text,
            content: content.to_string(),
            metadata: BTreeMap::new(),
        }
    }

    pub fn decision(question: &str, options: &[&str]) -> Self {
        let mut meta = BTreeMap::new();
        for (i, opt) in options.iter().enumerate() {
            meta.insert(format!("option_{}", i), opt.to_string());
        }
        Self {
            body_type: BodyType::Decision,
            content: question.to_string(),
            metadata: meta,
        }
    }

    pub fn status(state: &str, details: &str) -> Self {
        let mut meta = BTreeMap::new();
        meta.insert("state".to_string(), state.to_string());
        Self {
            body_type: BodyType::Status,
            content: details.to_string(),
            metadata: meta,
        }
    }

    pub fn handoff(context: &str) -> Self {
        Self {
            body_type: BodyType::Handoff,
            content: context.to_string(),
            metadata: BTreeMap::new(),
        }
    }

    pub fn work_result(task: &str, outcome: &str) -> Self {
        let mut meta = BTreeMap::new();
        meta.insert("task".to_string(), task.to_string());
        Self {
            body_type: BodyType::WorkResult,
            content: outcome.to_string(),
            metadata: meta,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pacing {
    pub urgency: u8,
    pub ttl_secs: u64,
    pub expects_reply: bool,
}

impl Pacing {
    pub fn background() -> Self {
        Self { urgency: 0, ttl_secs: 0, expects_reply: false }
    }

    pub fn normal() -> Self {
        Self { urgency: 3, ttl_secs: 0, expects_reply: false }
    }

    pub fn urgent() -> Self {
        Self { urgency: 5, ttl_secs: 0, expects_reply: true }
    }

    pub fn is_stale(&self, sent_at: u64) -> bool {
        if self.ttl_secs == 0 { return false; }
        now_epoch().saturating_sub(sent_at) > self.ttl_secs
    }
}

#[derive(Debug, Clone)]
pub struct Envelope {
    pub id: String,
    pub from: String,
    pub to: Target,
    pub body: Body,
    pub pacing: Pacing,
    pub timestamp: u64,
    pub delivered: bool,
    pub delivery_transport: Option<TransportKind>,
}

impl Envelope {
    pub fn new(from: &str, to: Target, body: Body, pacing: Pacing) -> Self {
        Self {
            id: make_id(),
            from: from.to_string(),
            to,
            body,
            pacing,
            timestamp: now_epoch(),
            delivered: false,
            delivery_transport: None,
        }
    }

    pub fn is_stale(&self) -> bool {
        self.pacing.is_stale(self.timestamp)
    }

    pub fn mark_delivered(&mut self, via: TransportKind) {
        self.delivered = true;
        self.delivery_transport = Some(via);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryResult {
    Delivered(TransportKind),
    Queued,
    AllTransportsFailed,
}

pub struct PresenceRegistry {
    seats: BTreeMap<String, Seat>,
    channels: BTreeMap<String, Vec<String>>,
}

impl PresenceRegistry {
    pub fn new() -> Self {
        Self {
            seats: BTreeMap::new(),
            channels: BTreeMap::new(),
        }
    }

    pub fn register_seat(&mut self, seat: Seat) {
        let id = seat.id.clone();
        self.seats.insert(id.clone(), seat);
        self.channels
            .entry("all".to_string())
            .or_default()
            .push(id);
    }

    pub fn get_seat(&self, id: &str) -> Option<&Seat> {
        self.seats.get(id)
    }

    pub fn get_seat_mut(&mut self, id: &str) -> Option<&mut Seat> {
        self.seats.get_mut(id)
    }

    pub fn join_channel(&mut self, seat_id: &str, channel: &str) {
        self.channels
            .entry(channel.to_string())
            .or_default()
            .push(seat_id.to_string());
    }

    pub fn channel_members(&self, channel: &str) -> Vec<&str> {
        self.channels
            .get(channel)
            .map(|members| members.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default()
    }

    pub fn all_seats(&self) -> Vec<&Seat> {
        self.seats.values().collect()
    }

    pub fn active_seats(&self) -> Vec<&Seat> {
        self.seats.values()
            .filter(|s| matches!(s.state, SeatState::Active | SeatState::Busy { .. } | SeatState::InMinecraft))
            .collect()
    }

    pub fn resolve_target(&self, target: &Target) -> Vec<&Seat> {
        match target {
            Target::Seat(id) => {
                self.seats.get(id).into_iter().collect()
            }
            Target::Channel(ch) => {
                self.channel_members(ch)
                    .into_iter()
                    .filter_map(|id| self.seats.get(id))
                    .collect()
            }
            Target::All => self.all_seats(),
            Target::Justin => {
                self.seats.get("justin").into_iter().collect()
            }
        }
    }
}

pub struct MessageStore {
    messages: Vec<Envelope>,
    per_seat: BTreeMap<String, Vec<usize>>,
}

impl MessageStore {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            per_seat: BTreeMap::new(),
        }
    }

    pub fn deposit(&mut self, env: Envelope) -> usize {
        let idx = self.messages.len();
        match &env.to {
            Target::Seat(id) => {
                self.per_seat.entry(id.clone()).or_default().push(idx);
            }
            Target::Channel(_) | Target::All | Target::Justin => {}
        }
        self.messages.push(env);
        idx
    }

    pub fn get(&self, idx: usize) -> Option<&Envelope> {
        self.messages.get(idx)
    }

    pub fn get_mut(&mut self, idx: usize) -> Option<&mut Envelope> {
        self.messages.get_mut(idx)
    }

    pub fn unread_for(&self, seat_id: &str) -> Vec<&Envelope> {
        self.per_seat
            .get(seat_id)
            .map(|indices| {
                indices.iter()
                    .filter_map(|&i| self.messages.get(i))
                    .filter(|e| !e.delivered && !e.is_stale())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    pub fn undelivered_count(&self) -> usize {
        self.messages.iter().filter(|e| !e.delivered).count()
    }
}

pub struct MessageBus {
    pub registry: PresenceRegistry,
    pub store: MessageStore,
}

impl MessageBus {
    pub fn new() -> Self {
        Self {
            registry: PresenceRegistry::new(),
            store: MessageStore::new(),
        }
    }

    pub fn send(&mut self, from: &str, to: Target, body: Body, pacing: Pacing) -> (usize, DeliveryResult) {
        let env = Envelope::new(from, to.clone(), body, pacing);
        let idx = self.store.deposit(env);

        let seats = self.registry.resolve_target(&to);
        if seats.is_empty() {
            return (idx, DeliveryResult::Queued);
        }

        for seat in seats {
            if let Some(transport) = seat.transport.transports.first() {
                if let Some(env) = self.store.get_mut(idx) {
                    env.mark_delivered(transport.clone());
                    return (idx, DeliveryResult::Delivered(transport.clone()));
                }
            }
        }

        (idx, DeliveryResult::Queued)
    }

    pub fn register_default_seats(&mut self) {
        let grokbot = Seat::new("grokbot", "Grok Bot", TransportChain::multi(vec![
            TransportKind::Hall,
            TransportKind::Room { seat_name: "Grok Bot".to_string() },
            TransportKind::Mail,
        ]));

        let aleph = Seat::new("aleph", "Aleph", TransportChain::multi(vec![
            TransportKind::Room { seat_name: "Aleph".to_string() },
            TransportKind::A2A { mailbox_path: "aleph".to_string() },
            TransportKind::Mail,
        ]));

        let bet = Seat::new("bet", "Bet", TransportChain::multi(vec![
            TransportKind::Room { seat_name: "Bet".to_string() },
            TransportKind::Mail,
        ]));

        let claude_chat = Seat::new("claude-chat", "Claude Chat", TransportChain::multi(vec![
            TransportKind::Room { seat_name: "claude-chat".to_string() },
            TransportKind::CCR { session_id: String::new() },
            TransportKind::Mail,
        ]));

        let cloud = Seat::new("cloud", "Cloud", TransportChain::multi(vec![
            TransportKind::Room { seat_name: "Cloud".to_string() },
            TransportKind::Mail,
        ]));

        let justin = Seat::new("justin", "Justin", TransportChain::multi(vec![
            TransportKind::Room { seat_name: "justin".to_string() },
            TransportKind::Hall,
            TransportKind::Mail,
        ]));

        self.registry.register_seat(grokbot);
        self.registry.register_seat(aleph);
        self.registry.register_seat(bet);
        self.registry.register_seat(claude_chat);
        self.registry.register_seat(cloud);
        self.registry.register_seat(justin);

        for id in ["grokbot", "aleph", "bet", "claude-chat", "cloud", "justin"] {
            self.registry.join_channel(id, "hall");
            self.registry.join_channel(id, "room");
        }
    }

    pub fn seat_count(&self) -> usize {
        self.registry.seats.len()
    }

    pub fn pending_for(&self, seat_id: &str) -> usize {
        self.store.unread_for(seat_id).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_envelope_creation() {
        let env = Envelope::new(
            "grokbot",
            Target::seat("aleph"),
            Body::text("hello from grok"),
            Pacing::normal(),
        );
        assert!(!env.id.is_empty());
        assert_eq!(env.from, "grokbot");
        assert!(!env.delivered);
        assert!(!env.is_stale());
    }

    #[test]
    fn test_pacing_never_stale_zero_ttl() {
        let p = Pacing::background();
        assert!(!p.is_stale(0));
        assert!(!p.is_stale(now_epoch()));
    }

    #[test]
    fn test_registry_resolve() {
        let mut reg = PresenceRegistry::new();
        let s = Seat::new("grokbot", "Grok Bot", TransportChain::single(TransportKind::Hall));
        reg.register_seat(s);

        let resolved = reg.resolve_target(&Target::seat("grokbot"));
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].id, "grokbot");

        let resolved = reg.resolve_target(&Target::seat("unknown"));
        assert_eq!(resolved.len(), 0);
    }

    #[test]
    fn test_registry_channels() {
        let mut reg = PresenceRegistry::new();
        let g = Seat::new("grokbot", "Grok Bot", TransportChain::single(TransportKind::Hall));
        let a = Seat::new("aleph", "Aleph", TransportChain::single(TransportKind::Mail));
        reg.register_seat(g);
        reg.register_seat(a);
        reg.join_channel("grokbot", "hall");
        reg.join_channel("aleph", "hall");

        let members = reg.channel_members("hall");
        assert_eq!(members.len(), 2);
    }

    #[test]
    fn test_message_store() {
        let mut store = MessageStore::new();
        let env = Envelope::new("grokbot", Target::seat("aleph"), Body::text("hi"), Pacing::normal());
        let idx = store.deposit(env);
        assert_eq!(store.message_count(), 1);
        assert_eq!(store.undelivered_count(), 1);

        let unread = store.unread_for("aleph");
        assert_eq!(unread.len(), 1);
        assert_eq!(unread[0].body.content, "hi");

        store.get_mut(idx).unwrap().mark_delivered(TransportKind::Mail);
        assert_eq!(store.undelivered_count(), 0);
        assert_eq!(store.unread_for("aleph").len(), 0);
    }

    #[test]
    fn test_bus_send() {
        let mut bus = MessageBus::new();
        bus.register_default_seats();
        assert_eq!(bus.seat_count(), 6);

        let (idx, result) = bus.send(
            "grokbot",
            Target::seat("aleph"),
            Body::text("test message"),
            Pacing::normal(),
        );
        assert!(matches!(result, DeliveryResult::Delivered(_)));
        assert!(bus.store.get(idx).unwrap().delivered);
    }

    #[test]
    fn test_bus_send_unknown_seat() {
        let mut bus = MessageBus::new();
        let (_, result) = bus.send(
            "grokbot",
            Target::seat("nobody"),
            Body::text("hello?"),
            Pacing::normal(),
        );
        assert_eq!(result, DeliveryResult::Queued);
    }

    #[test]
    fn test_body_types() {
        let text = Body::text("hello");
        assert_eq!(text.body_type, BodyType::Text);
        assert_eq!(text.content, "hello");

        let decision = Body::decision("merge?", &["yes", "no", "defer"]);
        assert_eq!(decision.body_type, BodyType::Decision);
        assert_eq!(decision.metadata.len(), 3);

        let status = Body::status("building", "running gate V10");
        assert_eq!(status.body_type, BodyType::Status);

        let handoff = Body::handoff("continuing Meridian's v0.7.0 work");
        assert_eq!(handoff.body_type, BodyType::Handoff);

        let result = Body::work_result("roundtrip-verify", "6220/6220 passed");
        assert_eq!(result.body_type, BodyType::WorkResult);
    }

    #[test]
    fn test_transport_chain() {
        let chain = TransportChain::multi(vec![
            TransportKind::Hall,
            TransportKind::Room { seat_name: "Grok Bot".to_string() },
            TransportKind::Mail,
        ]);
        assert_eq!(chain.transports.len(), 3);
    }

    #[test]
    fn test_seat_state() {
        let mut seat = Seat::new("test", "Test", TransportChain::single(TransportKind::Mail));
        assert_eq!(seat.state, SeatState::Idle);
        assert_eq!(seat.state.as_str(), "idle");

        seat.set_state(SeatState::Busy { task: "building V10".to_string() });
        assert_eq!(seat.state.as_str(), "busy");

        seat.set_state(SeatState::InMinecraft);
        assert_eq!(seat.state.as_str(), "in_minecraft");
    }

    #[test]
    fn test_all_target_resolution() {
        let mut bus = MessageBus::new();
        bus.register_default_seats();
        let all = bus.registry.resolve_target(&Target::All);
        assert_eq!(all.len(), 6);
    }

    #[test]
    fn test_pending_messages() {
        let mut bus = MessageBus::new();
        bus.register_default_seats();
        assert_eq!(bus.pending_for("aleph"), 0);

        bus.send("grokbot", Target::seat("aleph"), Body::text("msg1"), Pacing::normal());
        bus.send("grokbot", Target::seat("aleph"), Body::text("msg2"), Pacing::normal());
        // Both are delivered immediately (first transport succeeds)
        assert_eq!(bus.pending_for("aleph"), 0);
    }
}
