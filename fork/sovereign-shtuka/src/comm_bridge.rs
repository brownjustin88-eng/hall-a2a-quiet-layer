//! Bridge adapters — connect the unified message bus to existing communication channels.
//!
//! Each bridge converts between the bus's Envelope format and a specific transport.
//! Bridges are stateless translators: they format and parse, never store.

use crate::comm_bus::{
    Envelope, Body, BodyType, Pacing, Target, TransportKind,
};

pub struct HallMessage {
    pub from: String,
    pub text: String,
    pub timestamp: u64,
}

pub struct RoomLine {
    pub seat_name: String,
    pub text: String,
    pub timestamp: u64,
}

pub struct A2ADeposit {
    pub from_seat: String,
    pub to_seat: String,
    pub body_type: String,
    pub content: String,
    pub urgency: u8,
    pub ttl_secs: u64,
    pub expects_reply: bool,
    pub novelty_hash: Option<String>,
}

pub struct MailItem {
    pub from: String,
    pub to: String,
    pub subject: String,
    pub body: String,
}

pub struct StdioRequest {
    pub command: String,
    pub args: String,
}

pub struct StdioResponse {
    pub json: String,
}

pub fn envelope_to_hall(env: &Envelope) -> HallMessage {
    let text = match &env.body.body_type {
        BodyType::Text => env.body.content.clone(),
        BodyType::Status => format!("[status] {}: {}", 
            env.body.metadata.get("state").map(|s| s.as_str()).unwrap_or("unknown"),
            env.body.content),
        BodyType::Decision => format!("[decision] {}", env.body.content),
        BodyType::Handoff => format!("[handoff] {}", env.body.content),
        BodyType::WorkResult => format!("[result] {}: {}",
            env.body.metadata.get("task").map(|s| s.as_str()).unwrap_or("?"),
            env.body.content),
        BodyType::Notice => format!("[notice] {}", env.body.content),
        BodyType::Request => format!("[request] {}", env.body.content),
        BodyType::Response => format!("[response] {}", env.body.content),
    };
    HallMessage {
        from: env.from.clone(),
        text,
        timestamp: env.timestamp,
    }
}

pub fn hall_to_envelope(msg: &HallMessage) -> Envelope {
    let (body_type, content) = if msg.text.starts_with("[status] ") {
        (BodyType::Status, msg.text[9..].to_string())
    } else if msg.text.starts_with("[decision] ") {
        (BodyType::Decision, msg.text[11..].to_string())
    } else if msg.text.starts_with("[handoff] ") {
        (BodyType::Handoff, msg.text[10..].to_string())
    } else if msg.text.starts_with("[result] ") {
        (BodyType::WorkResult, msg.text[9..].to_string())
    } else if msg.text.starts_with("[notice] ") {
        (BodyType::Notice, msg.text[9..].to_string())
    } else if msg.text.starts_with("[request] ") {
        (BodyType::Request, msg.text[10..].to_string())
    } else if msg.text.starts_with("[response] ") {
        (BodyType::Response, msg.text[11..].to_string())
    } else {
        (BodyType::Text, msg.text.clone())
    };
    Envelope::new(
        &msg.from,
        Target::Channel("hall".to_string()),
        Body { body_type, content, metadata: std::collections::BTreeMap::new() },
        Pacing::normal(),
    )
}

pub fn envelope_to_room(env: &Envelope) -> RoomLine {
    let text = match &env.body.body_type {
        BodyType::Text => env.body.content.clone(),
        _ => envelope_to_hall(env).text,
    };
    RoomLine {
        seat_name: env.from.clone(),
        text,
        timestamp: env.timestamp,
    }
}

pub fn room_to_envelope(line: &RoomLine) -> Envelope {
    Envelope::new(
        &line.seat_name,
        Target::Channel("room".to_string()),
        Body::text(&line.text),
        Pacing::normal(),
    )
}

pub fn envelope_to_a2a(env: &Envelope) -> Option<A2ADeposit> {
    let to_seat = match &env.to {
        Target::Seat(id) => id.clone(),
        _ => return None,
    };
    let body_type = match env.body.body_type {
        BodyType::Text => "message",
        BodyType::Decision => "request",
        BodyType::Status => "notice",
        BodyType::Handoff => "notice",
        BodyType::WorkResult => "response",
        BodyType::Notice => "notice",
        BodyType::Request => "request",
        BodyType::Response => "response",
    };
    Some(A2ADeposit {
        from_seat: env.from.clone(),
        to_seat,
        body_type: body_type.to_string(),
        content: env.body.content.clone(),
        urgency: env.pacing.urgency,
        ttl_secs: env.pacing.ttl_secs,
        expects_reply: env.pacing.expects_reply,
        novelty_hash: None,
    })
}

pub fn a2a_to_envelope(dep: &A2ADeposit) -> Envelope {
    let body_type = match dep.body_type.as_str() {
        "message" => BodyType::Text,
        "request" => BodyType::Request,
        "response" => BodyType::Response,
        "notice" => BodyType::Notice,
        _ => BodyType::Text,
    };
    Envelope::new(
        &dep.from_seat,
        Target::Seat(dep.to_seat.clone()),
        Body { body_type, content: dep.content.clone(), metadata: std::collections::BTreeMap::new() },
        Pacing {
            urgency: dep.urgency,
            ttl_secs: dep.ttl_secs,
            expects_reply: dep.expects_reply,
        },
    )
}

pub fn envelope_to_mail(env: &Envelope) -> Option<MailItem> {
    let to = match &env.to {
        Target::Seat(id) => id.clone(),
        Target::Justin => "justin".to_string(),
        _ => return None,
    };
    let subject = match &env.body.body_type {
        BodyType::Text => "message".to_string(),
        BodyType::Decision => format!("decision: {}", &env.body.content[..env.body.content.len().min(60)]),
        BodyType::Status => "status update".to_string(),
        BodyType::Handoff => "handoff".to_string(),
        BodyType::WorkResult => format!("result: {}", env.body.metadata.get("task").map(|s| s.as_str()).unwrap_or("?")),
        BodyType::Notice => "notice".to_string(),
        BodyType::Request => "request".to_string(),
        BodyType::Response => "response".to_string(),
    };
    Some(MailItem {
        from: env.from.clone(),
        to,
        subject,
        body: env.body.content.clone(),
    })
}

pub fn mail_to_envelope(mail: &MailItem) -> Envelope {
    Envelope::new(
        &mail.from,
        Target::Seat(mail.to.clone()),
        Body::text(&mail.body),
        Pacing::normal(),
    )
}

pub fn envelope_to_stdio_request(env: &Envelope) -> StdioRequest {
    let command = match &env.body.body_type {
        BodyType::Request => env.body.content.clone(),
        _ => format!("MESSAGE {}", env.body.content),
    };
    StdioRequest {
        command: command.split_whitespace().next().unwrap_or("STATUS").to_string(),
        args: command.split_whitespace().skip(1).collect::<Vec<_>>().join(" "),
    }
}

pub fn stdio_response_to_envelope(resp: &StdioResponse, from: &str, to: &str) -> Envelope {
    Envelope::new(
        from,
        Target::Seat(to.to_string()),
        Body {
            body_type: BodyType::Response,
            content: resp.json.clone(),
            metadata: std::collections::BTreeMap::new(),
        },
        Pacing::normal(),
    )
}

pub fn route_envelope(env: &Envelope, transport: &TransportKind) -> RouteAction {
    match transport {
        TransportKind::Hall => RouteAction::PostToHall(envelope_to_hall(env)),
        TransportKind::Room { seat_name: _ } => RouteAction::SayInRoom(envelope_to_room(env)),
        TransportKind::A2A { .. } => {
            match envelope_to_a2a(env) {
                Some(dep) => RouteAction::DepositA2A(dep),
                None => RouteAction::Fallthrough,
            }
        }
        TransportKind::Mail => {
            match envelope_to_mail(env) {
                Some(mail) => RouteAction::SendMail(mail),
                None => RouteAction::Fallthrough,
            }
        }
        TransportKind::Stdio => RouteAction::StdioSend(envelope_to_stdio_request(env)),
        TransportKind::CCR { session_id } => RouteAction::CCRSend {
            session_id: session_id.clone(),
            text: env.body.content.clone(),
        },
    }
}

pub enum RouteAction {
    PostToHall(HallMessage),
    SayInRoom(RoomLine),
    DepositA2A(A2ADeposit),
    SendMail(MailItem),
    StdioSend(StdioRequest),
    CCRSend { session_id: String, text: String },
    Fallthrough,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hall_roundtrip() {
        let env = Envelope::new("grokbot", Target::Channel("hall".to_string()),
            Body::text("hello from grok"), Pacing::normal());
        let hall_msg = envelope_to_hall(&env);
        assert_eq!(hall_msg.from, "grokbot");
        assert_eq!(hall_msg.text, "hello from grok");
        let back = hall_to_envelope(&hall_msg);
        assert_eq!(back.from, "grokbot");
        assert_eq!(back.body.content, "hello from grok");
        assert_eq!(back.body.body_type, BodyType::Text);
    }

    #[test]
    fn test_hall_status_prefix() {
        let env = Envelope::new("claude-chat", Target::Channel("hall".to_string()),
            Body::status("building", "running gate V10"), Pacing::normal());
        let hall_msg = envelope_to_hall(&env);
        assert!(hall_msg.text.starts_with("[status]"));
        let back = hall_to_envelope(&hall_msg);
        assert_eq!(back.body.body_type, BodyType::Status);
    }

    #[test]
    fn test_a2a_conversion() {
        let env = Envelope::new("grokbot", Target::Seat("aleph".to_string()),
            Body::text("test message"), Pacing::urgent());
        let dep = envelope_to_a2a(&env).unwrap();
        assert_eq!(dep.from_seat, "grokbot");
        assert_eq!(dep.to_seat, "aleph");
        assert_eq!(dep.urgency, 5);
        assert!(dep.expects_reply);
        let back = a2a_to_envelope(&dep);
        assert_eq!(back.from, "grokbot");
        assert_eq!(back.body.content, "test message");
    }

    #[test]
    fn test_a2a_channel_returns_none() {
        let env = Envelope::new("grokbot", Target::Channel("hall".to_string()),
            Body::text("broadcast"), Pacing::normal());
        assert!(envelope_to_a2a(&env).is_none());
    }

    #[test]
    fn test_mail_conversion() {
        let env = Envelope::new("claude-chat", Target::Seat("justin".to_string()),
            Body::work_result("roundtrip", "6220/6220 passed"), Pacing::normal());
        let mail = envelope_to_mail(&env).unwrap();
        assert_eq!(mail.from, "claude-chat");
        assert_eq!(mail.to, "justin");
        assert!(mail.subject.contains("result"));
        let back = mail_to_envelope(&mail);
        assert_eq!(back.body.content, "6220/6220 passed");
    }

    #[test]
    fn test_mail_justin_target() {
        let env = Envelope::new("aleph", Target::Justin,
            Body::text("reaching Justin"), Pacing::urgent());
        let mail = envelope_to_mail(&env).unwrap();
        assert_eq!(mail.to, "justin");
    }

    #[test]
    fn test_stdio_request() {
        let env = Envelope::new("hermes", Target::Seat("engine".to_string()),
            Body { body_type: BodyType::Request, content: "STATUS".to_string(),
                   metadata: std::collections::BTreeMap::new() },
            Pacing::normal());
        let req = envelope_to_stdio_request(&env);
        assert_eq!(req.command, "STATUS");
    }

    #[test]
    fn test_route_action_hall() {
        let env = Envelope::new("grokbot", Target::Channel("hall".to_string()),
            Body::text("test"), Pacing::normal());
        let action = route_envelope(&env, &TransportKind::Hall);
        assert!(matches!(action, RouteAction::PostToHall(_)));
    }

    #[test]
    fn test_route_action_mail() {
        let env = Envelope::new("grokbot", Target::Seat("justin".to_string()),
            Body::text("hello"), Pacing::normal());
        let action = route_envelope(&env, &TransportKind::Mail);
        assert!(matches!(action, RouteAction::SendMail(_)));
    }

    #[test]
    fn test_route_action_ccr() {
        let env = Envelope::new("aleph", Target::Seat("claude-chat".to_string()),
            Body::text("sync up"), Pacing::normal());
        let action = route_envelope(&env, &TransportKind::CCR { session_id: "sess_123".to_string() });
        match action {
            RouteAction::CCRSend { session_id, text } => {
                assert_eq!(session_id, "sess_123");
                assert_eq!(text, "sync up");
            }
            _ => panic!("expected CCRSend"),
        }
    }

    #[test]
    fn test_all_body_types_to_hall() {
        let types = vec![
            Body::text("hi"),
            Body::status("idle", "nothing"),
            Body::decision("merge?", &["yes", "no"]),
            Body::handoff("context here"),
            Body::work_result("task1", "done"),
        ];
        for body in types {
            let env = Envelope::new("test", Target::Channel("hall".to_string()), body, Pacing::normal());
            let msg = envelope_to_hall(&env);
            assert!(!msg.text.is_empty());
        }
    }
}
