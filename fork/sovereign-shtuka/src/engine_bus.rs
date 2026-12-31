//! Message bus integration for sovereign-engine serve-stdio mode.
//! Adds BUS, SEND, SEATS, PENDING, STATE commands to the stdio protocol.

use crate::comm_bus::{
    MessageBus, Seat, TransportChain, TransportKind, Target,
    Body, Pacing, SeatState,
};

pub struct EngineBus {
    pub bus: MessageBus,
}

impl EngineBus {
    pub fn new() -> Self {
        let mut bus = MessageBus::new();
        bus.register_default_seats();

        // Add engine and meridian seats not in defaults
        let engine = Seat::new("engine", "Sovereign Engine", TransportChain::single(TransportKind::Stdio));
        let meridian = Seat::new("meridian", "Meridian", TransportChain::multi(vec![
            TransportKind::A2A { mailbox_path: "meridian/inbox".to_string() },
            TransportKind::Mail,
        ]));
        bus.registry.register_seat(engine);
        bus.registry.register_seat(meridian);
        bus.registry.join_channel("engine", "hall");
        bus.registry.join_channel("engine", "room");
        bus.registry.join_channel("meridian", "hall");
        bus.registry.join_channel("meridian", "room");

        EngineBus { bus }
    }

    pub fn handle_command(&mut self, cmd: &str, args: &str) -> String {
        match cmd {
            "BUS" => self.cmd_bus(),
            "SEATS" => self.cmd_seats(),
            "PENDING" => self.cmd_pending(args),
            "SEND" => self.cmd_send(args),
            "STATE" => self.cmd_state(args),
            _ => format!("{{\"error\":\"unknown bus command: {}\"}}", cmd),
        }
    }

    fn cmd_bus(&self) -> String {
        let total = self.bus.store.message_count();
        let undelivered = self.bus.store.undelivered_count();
        let seats: Vec<String> = self.bus.registry.all_seats().iter().map(|s| {
            format!("{{\"id\":\"{}\",\"name\":\"{}\",\"state\":\"{}\"}}", 
                s.id, s.display_name, s.state.as_str())
        }).collect();
        format!("{{\"bus\":true,\"seats\":[{}],\"messages\":{},\"undelivered\":{}}}",
            seats.join(","), total, undelivered)
    }

    fn cmd_seats(&self) -> String {
        let active: Vec<String> = self.bus.registry.active_seats().iter().map(|s| {
            format!("\"{}\"", s.id)
        }).collect();
        format!("{{\"active_seats\":[{}],\"count\":{}}}", active.join(","), active.len())
    }

    fn cmd_pending(&self, args: &str) -> String {
        let seat_id = args.trim();
        if seat_id.is_empty() {
            return "{\"error\":\"PENDING <seat_id>\"}".to_string();
        }
        let pending = self.bus.store.unread_for(seat_id);
        let items: Vec<String> = pending.iter().map(|env| {
            format!("{{\"from\":\"{}\",\"type\":\"{:?}\",\"content\":\"{}\"}}",
                env.from, env.body.body_type,
                env.body.content.chars().take(80).collect::<String>())
        }).collect();
        let count = items.len();
        format!("{{\"seat\":\"{}\",\"pending\":[{}],\"count\":{}}}", 
            seat_id, items.join(","), count)
    }

    fn cmd_send(&mut self, args: &str) -> String {
        let parts: Vec<&str> = args.splitn(3, ' ').collect();
        if parts.len() < 3 {
            return "{\"error\":\"SEND <from> <to> <text>\"}".to_string();
        }
        let from = parts[0];
        let to_str = parts[1];
        let text = parts[2];

        let target = if to_str == "@all" {
            Target::All
        } else if to_str == "@justin" {
            Target::Justin
        } else if to_str.starts_with('#') {
            Target::Channel(to_str[1..].to_string())
        } else {
            Target::Seat(to_str.to_string())
        };

        let (idx, result) = self.bus.send(from, target, Body::text(text), Pacing::normal());
        format!("{{\"sent\":true,\"idx\":{},\"result\":\"{:?}\"}}", idx, result)
    }

    fn cmd_state(&mut self, args: &str) -> String {
        let parts: Vec<&str> = args.splitn(2, ' ').collect();
        if parts.len() < 2 {
            return "{\"error\":\"STATE <seat_id> <active|idle|busy|away|minecraft>\"}".to_string();
        }
        let seat_id = parts[0];
        let state = match parts[1].trim().to_lowercase().as_str() {
            "active" => SeatState::Active,
            "idle" => SeatState::Idle,
            "busy" => SeatState::Busy { task: "working".to_string() },
            "away" => SeatState::Away,
            "minecraft" => SeatState::InMinecraft,
            other => return format!("{{\"error\":\"unknown state: {}\"}}", other),
        };
        if let Some(seat) = self.bus.registry.get_seat_mut(seat_id) {
            seat.set_state(state);
            format!("{{\"ok\":true,\"seat\":\"{}\",\"state\":\"{}\"}}", seat_id, seat.state.as_str())
        } else {
            format!("{{\"error\":\"unknown seat: {}\"}}", seat_id)
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_bus_creation() {
        let bus = EngineBus::new();
        let status = bus.cmd_bus();
        assert!(status.contains("\"bus\":true"));
        assert!(status.contains("grokbot"));
        assert!(status.contains("aleph"));
        assert!(status.contains("justin"));
        assert!(status.contains("engine"));
        assert!(status.contains("meridian"));
    }

    #[test]
    fn test_engine_bus_seat_count() {
        let bus = EngineBus::new();
        assert_eq!(bus.bus.seat_count(), 8);
    }

    #[test]
    fn test_engine_bus_send_direct() {
        let mut bus = EngineBus::new();
        let result = bus.cmd_send("grokbot aleph hello friend");
        assert!(result.contains("\"sent\":true"));
        assert_eq!(bus.bus.store.message_count(), 1);
    }

    #[test]
    fn test_engine_bus_send_channel() {
        let mut bus = EngineBus::new();
        let result = bus.cmd_send("grokbot #hall test broadcast");
        assert!(result.contains("\"sent\":true"));
    }

    #[test]
    fn test_engine_bus_state_change() {
        let mut bus = EngineBus::new();
        let result = bus.cmd_state("grokbot minecraft");
        assert!(result.contains("\"ok\":true"));
        assert!(result.contains("in_minecraft"));
    }

    #[test]
    fn test_engine_bus_pending_empty() {
        let bus = EngineBus::new();
        let pending = bus.cmd_pending("grokbot");
        assert!(pending.contains("\"count\":0"));
    }

    #[test]
    fn test_engine_bus_multi_message() {
        let mut bus = EngineBus::new();
        bus.cmd_send("aleph grokbot need help with transport");
        bus.cmd_send("bet grokbot same question from me");
        assert_eq!(bus.bus.store.message_count(), 2);
    }

    #[test]
    fn test_engine_bus_send_all() {
        let mut bus = EngineBus::new();
        let result = bus.cmd_send("claude-chat @all status update");
        assert!(result.contains("\"sent\":true"));
    }

    #[test]
    fn test_engine_bus_send_justin() {
        let mut bus = EngineBus::new();
        let result = bus.cmd_send("grokbot @justin important message");
        assert!(result.contains("\"sent\":true"));
    }
}
