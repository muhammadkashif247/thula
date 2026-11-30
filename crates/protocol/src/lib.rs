//! Wire types for the Thulla WebSocket and REST protocol (SPEC section 4 and 6).
//! Mirrors `packages/shared-types/src/index.ts`.

mod client;
mod rest;
mod server;
mod view;

pub use client::{
    ChatSend, ClientMessage, EmojiSend, GamePlay, RoomJoin, RoomKick, RoomLock, RoomSettings, SoundPlay, TakeAnswer,
};
pub use rest::{CreateRoomResponse, Pack, RoomExistsResponse, SoundDef};
pub use server::{
    ChatMessage, EmojiSent, ErrorCode, ErrorPayload, HandUpdate, ServerMessage, SoundPlayed, TrickResolved,
};
pub use thulla_engine::{Card, Settings, Suit, TrickKind};
pub use view::{LastRound, PlayerView, RoomStatus, RoomView, TakeRequestView, TrickPlay};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(v: serde_json::Value) -> ClientMessage {
        serde_json::from_value(v).expect("client message should parse")
    }

    #[test]
    fn ping_parses_with_and_without_null_payload() {
        assert_eq!(parse(json!({"type": "ping"})), ClientMessage::Ping);
        assert_eq!(
            parse(json!({"type": "ping", "payload": null})),
            ClientMessage::Ping
        );
    }

    #[test]
    fn game_start_parses_with_and_without_null_payload() {
        assert_eq!(
            parse(json!({"type": "game:start"})),
            ClientMessage::GameStart
        );
        assert_eq!(
            parse(json!({"type": "game:start", "payload": null})),
            ClientMessage::GameStart
        );
    }

    #[test]
    fn room_join_parses() {
        let msg = parse(json!({
            "type": "room:join",
            "payload": {"code": "K7MQ2X", "name": "Asha", "guestId": "g-1"}
        }));
        assert_eq!(
            msg,
            ClientMessage::RoomJoin(RoomJoin {
                code: "K7MQ2X".into(),
                name: "Asha".into(),
                guest_id: "g-1".into(),
            })
        );
    }

    #[test]
    fn game_play_sound_id_is_optional() {
        let card = json!({"suit": "S", "rank": 14, "deck": 0});
        let missing = parse(json!({"type": "game:play", "payload": {"card": card}}));
        let null = parse(json!({"type": "game:play", "payload": {"card": card, "soundId": null}}));
        let set =
            parse(json!({"type": "game:play", "payload": {"card": card, "soundId": "fahhh", "cards": []}}));
        let expected_card = Card {
            suit: Suit::S,
            rank: 14,
            deck: 0,
        };
        assert_eq!(
            missing,
            ClientMessage::GamePlay(GamePlay {
                card: expected_card,
                sound_id: None
            })
        );
        assert_eq!(
            null,
            ClientMessage::GamePlay(GamePlay {
                card: expected_card,
                sound_id: None
            })
        );
        assert_eq!(
            set,
            ClientMessage::GamePlay(GamePlay {
                card: expected_card,
                sound_id: Some("fahhh".into())
            })
        );
    }

    #[test]
    fn settings_and_kick_parse() {
        let settings = json!({
            "turnSeconds": 30, "targetPoints": 6, "doubleDeck": false,
            "firstCardWins": true, "drawRuleForAll": false, "adultSounds": true
        });
        match parse(json!({"type": "room:settings", "payload": {"settings": settings}})) {
            ClientMessage::RoomSettings(RoomSettings { settings }) => {
                assert_eq!(settings.turn_seconds, 30);
                assert!(settings.adult_sounds);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            parse(json!({"type": "room:kick", "payload": {"playerId": "p2"}})),
            ClientMessage::RoomKick(RoomKick {
                player_id: "p2".into()
            })
        );
    }

    #[test]
    fn unknown_type_is_rejected() {
        assert!(serde_json::from_value::<ClientMessage>(json!({"type": "nope"})).is_err());
    }

    #[test]
    fn pong_serializes_as_bare_type() {
        let v = serde_json::to_value(ServerMessage::Pong).unwrap();
        assert_eq!(v["type"], "pong");
        assert!(v.get("payload").is_none() || v["payload"].is_null());
    }

    #[test]
    fn trick_resolved_matches_ts_shape() {
        let msg = ServerMessage::TrickResolved(TrickResolved {
            kind: TrickKind::Thulla,
            from_player: Some("p1".into()),
            winner: "p2".into(),
            sound_id: Some("fahhh".into()),
            cards: vec![],
        });
        assert_eq!(
            serde_json::to_value(&msg).unwrap(),
            json!({
                "type": "trick:resolved",
                "payload": {"kind": "thulla", "fromPlayer": "p1", "winner": "p2", "soundId": "fahhh", "cards": []}
            })
        );
        let first = ServerMessage::TrickResolved(TrickResolved {
            kind: TrickKind::FirstTrick,
            from_player: None,
            winner: "p2".into(),
            sound_id: None,
            cards: vec![],
        });
        let v = serde_json::to_value(&first).unwrap();
        assert_eq!(v["payload"]["kind"], "firstTrick");
        assert!(v["payload"]["fromPlayer"].is_null());
    }

    #[test]
    fn hand_update_and_error_shapes() {
        let card = Card {
            suit: Suit::H,
            rank: 10,
            deck: 1,
        };
        let hand = ServerMessage::HandUpdate(HandUpdate {
            hand: vec![card],
            legal: vec![card],
        });
        assert_eq!(
            serde_json::to_value(&hand).unwrap(),
            json!({
                "type": "hand:update",
                "payload": {"hand": [{"suit": "H", "rank": 10, "deck": 1}], "legal": [{"suit": "H", "rank": 10, "deck": 1}]}
            })
        );
        let err = ServerMessage::Error(ErrorPayload::new(ErrorCode::NotYourTurn, "wait"));
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            json!({"type": "error", "payload": {"code": "NOT_YOUR_TURN", "message": "wait"}})
        );
    }

    #[test]
    fn room_state_round_trips_ts_shape() {
        let sample = json!({
            "type": "room:state",
            "payload": {
                "code": "K7MQ2X",
                "you": "p1",
                "hostId": "p1",
                "status": "roundOver",
                "settings": {
                    "turnSeconds": 15, "targetPoints": 6, "doubleDeck": false,
                    "firstCardWins": true, "drawRuleForAll": false, "adultSounds": false
                },
                "round": 2,
                "players": [
                    {"id": "p1", "name": "Asha", "seat": 0, "connected": true, "cardCount": 0, "out": false, "totalPenalty": 3, "left": false},
                    {"id": "p2", "name": "Ravi", "seat": 1, "connected": false, "cardCount": 0, "out": false, "totalPenalty": 0, "left": false}
                ],
                "turnPlayerId": null,
                "turnDeadline": null,
                "leadSuit": null,
                "trick": [{"playerId": "p1", "card": {"suit": "C", "rank": 2, "deck": 0}}],
                "wasteCount": 12,
                "isFirstTrick": false,
                "lastRound": {"finishOrder": ["p2", "p1"], "bhabhiId": "p1", "penalties": {"p2": 0, "p1": 3}},
                "winnerId": null,
                "takeRequest": {"from": "p1", "to": "p2"},
                "canTakeFrom": null,
                "locked": false
            }
        });
        let parsed: ServerMessage = serde_json::from_value(sample.clone()).unwrap();
        match &parsed {
            ServerMessage::RoomState(view) => {
                assert_eq!(view.status, RoomStatus::RoundOver);
                assert_eq!(view.players[0].total_penalty, 3);
                assert_eq!(view.last_round.as_ref().unwrap().penalties["p1"], 3);
                assert_eq!(view.trick[0].card.rank, 2);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(serde_json::to_value(&parsed).unwrap(), sample);
    }

    #[test]
    fn sound_def_and_rest_shapes() {
        let sound: SoundDef = serde_json::from_value(json!({
            "id": "tmkb", "label": "T.M.K.B. (18+)", "file": "/sounds/tmkb.mp3", "pack": "adult"
        }))
        .unwrap();
        assert_eq!(sound.pack, Pack::Adult);
        assert_eq!(
            serde_json::to_value(RoomExistsResponse {
                exists: true,
                player_count: 3,
                status: RoomStatus::Lobby,
                locked: false,
            })
            .unwrap(),
            json!({"exists": true, "playerCount": 3, "status": "lobby", "locked": false})
        );
        assert_eq!(
            serde_json::to_value(CreateRoomResponse {
                code: "K7MQ2X".into()
            })
            .unwrap(),
            json!({"code": "K7MQ2X"})
        );
    }

    #[test]
    fn leave_lock_and_left_shapes() {
        assert_eq!(parse(json!({"type": "room:leave"})), ClientMessage::RoomLeave);
        assert_eq!(
            parse(json!({"type": "room:lock", "payload": {"locked": true}})),
            ClientMessage::RoomLock(RoomLock { locked: true })
        );
        assert_eq!(
            serde_json::to_value(ServerMessage::RoomLeft).unwrap(),
            json!({"type": "room:left"})
        );
        assert_eq!(
            serde_json::to_value(ErrorCode::RoomLocked).unwrap(),
            json!("ROOM_LOCKED")
        );
        assert_eq!(
            serde_json::to_value(ErrorCode::RateLimited).unwrap(),
            json!("RATE_LIMITED")
        );
        assert_eq!(
            serde_json::to_value(ErrorCode::ServerFull).unwrap(),
            json!("SERVER_FULL")
        );
    }

    #[test]
    fn kicked_and_other_tab_error_codes_serialize_as_spec() {
        let kicked = ErrorPayload::new(ErrorCode::Kicked, "You were removed by the host");
        assert_eq!(
            serde_json::to_value(&kicked).unwrap(),
            json!({"code": "KICKED", "message": "You were removed by the host"})
        );
        assert_eq!(
            serde_json::to_value(ErrorCode::OtherTab).unwrap(),
            json!("OTHER_TAB")
        );
        let parsed: ErrorPayload =
            serde_json::from_value(json!({"code": "OTHER_TAB", "message": "x"})).unwrap();
        assert_eq!(parsed.code, ErrorCode::OtherTab);
    }
}
