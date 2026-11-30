# Thulla (Bhabhi) Online — Build Spec (source of truth)

Private game for friends. Host creates a room, shares a link, up to 10 friends join by typing a name (no signup).
Monorepo: Rust backend (Axum + tokio), React frontend (Vite + TS + Tailwind), Docker Compose.

If something is ambiguous, follow this file. Do NOT change contracts in this file without the planner.

## 1. Repo layout & ownership

```
thulla/
├── SPEC.md                    # planner only
├── Cargo.toml                 # Rust workspace (engine agent creates; server agent adds members)
├── crates/engine/             # ENGINE agent — pure game rules, no I/O, no async
├── crates/protocol/           # SERVER agent — serde message types
├── apps/server/               # SERVER agent — Axum binary
├── apps/web/                  # WEB agent — React + Vite
├── packages/shared-types/     # WEB agent — hand-written TS types mirroring section 4
├── config/sounds.json         # INFRA agent
├── apps/web/public/sounds/    # INFRA agent — placeholder clips
├── deploy/nginx.conf          # INFRA agent
├── apps/server/Dockerfile     # INFRA agent
├── apps/web/Dockerfile        # INFRA agent
├── docker-compose.yml         # INFRA agent
├── package.json, pnpm-workspace.yaml   # WEB agent
├── justfile, .gitignore, README.md, .dockerignore   # INFRA agent
```
Only touch files you own. Never delete other agents' files.

## 2. Game rules (engine)

- Cards: suits S,H,D,C; rank 2..=14 (14 = Ace, high). `deck` field 0 or 1 distinguishes twin cards.
- Players 3..=10, seats 0..n-1, play goes seat+1 (mod n), skipping players who are out.
- Deck: one 52-card deck; two decks (104) if n >= 7 OR settings.double_deck. Shuffle with a seeded RNG (`rand::rngs::StdRng::seed_from_u64(seed)`), deal one by one starting at seat 0 until empty.
- Opening: the lowest seat holding A♠ (any deck) leads and MUST play an A♠ as the very first card.
- Following: the leader may play any card (except opening). Lead suit = suit of the lead card. Each next active player must play the lead suit if they hold any; otherwise any card (a "thulla").
- Power: seat that played the highest rank of the LEAD suit in the current trick. Ties (identical rank, double deck): if `first_card_wins` the earlier player keeps power, else the later one takes it.
- FIRST trick of a round: everyone active plays (thullas do NOT end it), then all cards go to waste. Power holder leads next.
- Other tricks:
  - Thulla played → trick ends immediately; power holder picks up ALL cards of this trick into their hand; power holder leads next.
  - All active players followed suit → cards go to waste ("clean"); power holder leads next.
- Getting away (checked after each trick resolves, in seat order starting from the leader):
  - A player with 0 cards is out ("got away"), appended to finish order.
  - Exception: if the next leader (power holder) has 0 cards AND (exactly 2 players were active at the start of this trick OR settings.draw_rule_for_all) AND waste is not empty → they draw 1 random card from waste (seeded rng) and lead. Otherwise they get away and the lead passes to the next active player clockwise.
- Shootout: if exactly 2 players are active at the START of a (non-first) trick and a thulla is played, the round ends at once: the thulla player gets away (finish order), the other is the Bhabhi.
- Round over when <= 1 active player remains. The remaining player is the Bhabhi (appended last). If 0 remain, the last power holder is the Bhabhi (move them to last).
- Penalties per round by finish position: 1st = 0, 2nd = 1, last (Bhabhi) = 3, everyone else = 2. (With 3 players: 0,1,3.)
- Take cards: a seat earns a take credit when the next active player clockwise of it plays an off-suit thulla that ends a trick (not the opening trick, not a shootout) and it picks that trick up. On your own turn (never in the opening/first trick), before playing, with an unused credit against the current next active player, you may ask to take ALL their cards. They accept or deny. Accept: you get all their cards and they are out (got away); it is still your turn; the credit is used up. Deny: the credit is forfeited and you play normally.
- Auto-play (timeouts): the lowest legal card (lowest rank; tie → suit order S,H,D,C; then deck 0 first).

## 3. Engine API (crates/engine, crate name `thulla_engine`)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Suit { S, H, D, C }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Card { pub suit: Suit, pub rank: u8, pub deck: u8 }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub turn_seconds: u8,        // 0 = off; allowed 0,7,15,30,60 (default 15)
    pub target_points: u8,       // default 6
    pub double_deck: bool,       // default false (forced on at 7+ players)
    pub first_card_wins: bool,   // default true
    pub draw_rule_for_all: bool, // default false
    pub adult_sounds: bool,      // default false (engine ignores it)
}
impl Default for Settings { ... }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrickKind { Clean, Thulla, FirstTrick }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrickResult {
    pub kind: TrickKind,
    pub from: Option<usize>,   // seat that played the thulla (Thulla only)
    pub winner: usize,         // power holder (picks up on Thulla; leads next)
    pub cards: Vec<(usize, Card)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayOutcome {
    pub trick: Option<TrickResult>, // Some when this play finished a trick
    pub got_away: Vec<usize>,       // seats that got away due to this play
    pub drew_from_waste: Option<usize>,
    pub round_over: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("bad player count")] BadPlayerCount,
    #[error("not your turn")] NotYourTurn,
    #[error("card not in hand")] CardNotInHand,
    #[error("must follow suit")] MustFollowSuit,
    #[error("must lead ace of spades")] MustLeadAceOfSpades,
    #[error("round is over")] RoundOver,
}

pub struct Game { /* fields private or pub, your choice */ }
impl Game {
    pub fn new(num_players: usize, settings: &Settings, seed: u64) -> Result<Game, EngineError>;
    pub fn num_players(&self) -> usize;
    pub fn current_turn(&self) -> Option<usize>;          // None when round over
    pub fn hand(&self, seat: usize) -> &[Card];           // sorted by suit S,H,D,C then rank
    pub fn hand_len(&self, seat: usize) -> usize;
    pub fn legal_cards(&self, seat: usize) -> Vec<Card>;  // empty if not their turn
    pub fn play(&mut self, seat: usize, card: Card) -> Result<PlayOutcome, EngineError>;
    pub fn auto_play_card(&self, seat: usize) -> Option<Card>;
    pub fn lead_suit(&self) -> Option<Suit>;
    pub fn current_trick(&self) -> &[(usize, Card)];
    pub fn waste_len(&self) -> usize;
    pub fn is_first_trick(&self) -> bool;
    pub fn is_out(&self, seat: usize) -> bool;
    pub fn is_round_over(&self) -> bool;
    pub fn finish_order(&self) -> &[usize];               // includes Bhabhi last when over
    pub fn bhabhi(&self) -> Option<usize>;
    pub fn penalties(&self) -> Vec<u8>;                   // per seat; valid when over
    pub fn would_be_thulla(&self, seat: usize, card: Card) -> bool; // true if a legal play of `card` is off-suit and not the lead
}
```
Dependencies allowed: serde (derive), rand, thiserror. Dev: proptest.

## 4. Wire protocol (JSON over WebSocket at `/ws`)

Every message: `{"type": "<name>", "payload": {...}}` (payload omitted/null for none). Field names camelCase.
Card JSON: `{"suit":"S","rank":14,"deck":0}`. Settings JSON: camelCase of section 3.

### Client → Server
| type | payload |
|---|---|
| `room:join` | `{ code, name, guestId }` — name trimmed, 1–16 chars; same guestId rejoins same seat. `guestId` is a secret credential, never sent back out |
| `room:leave` | none — leave the room for good. Lobby/roundOver/gameOver: seat removed. Playing: seat stays as `left` and is auto-played until the round ends, then removed |
| `room:lock` | `{ locked: boolean }` host only. While locked, new players cannot join (seated players can still reconnect) |
| `room:settings` | `{ settings }` host only, lobby/roundOver/gameOver only |
| `game:start` | none — host only, >= 3 players. In lobby/gameOver: new game (penalties reset). In roundOver: next round |
| `game:play` | `{ card, soundId? }` |
| `room:kick` | `{ playerId }` host only, not during playing. The kicked guest cannot rejoin this room (`KICKED`) |
| `take:request` | none — on your turn, before playing; asks to take all cards of `canTakeFrom`. One per turn |
| `take:answer` | `{ accept: boolean }` — only the `takeRequest.to` player, while a request is pending |
| `emoji:send` | `{ emoji }` — one of `😂 🔥 😡 👏 🤣 😭 🙏 💀 🥳 👀 😎 🤡`; any room status. Shares the chat rate limit (600 ms); over it, dropped silently |
| `sound:play` | `{ soundId }` — must exist in the room's sounds and be allowed (Classic pack, or adult sounds enabled); any room status. Rate limit 2000 ms per player; over it, dropped silently |
| `ping` | none |

### Server → Client
| type | payload |
|---|---|
| `room:state` | RoomView (below), sent to each socket on every change (personalised `you`) |
| `room:left` | none — sent to the leaver after `room:leave`, right before their socket is unbound from the room |
| `hand:update` | `{ hand: Card[], legal: Card[] }` private to that player |
| `trick:resolved` | `{ kind: "clean"\|"thulla"\|"firstTrick", fromPlayer: string\|null, winner: string, soundId: string\|null, cards: {playerId, card}[] }` | (fromPlayer and winner are playerIds) |
| `error` | `{ code, message }` codes: `ROOM_NOT_FOUND, ROOM_FULL, ROOM_LOCKED, GAME_IN_PROGRESS, BAD_NAME, NOT_HOST, NOT_YOUR_TURN, ILLEGAL_CARD, NOT_ENOUGH_PLAYERS, BAD_REQUEST, KICKED, OTHER_TAB, RATE_LIMITED, SERVER_FULL` |
| `emoji` | `{ playerId, emoji }` broadcast to the room |
| `sound:played` | `{ playerId, soundId }` broadcast to the room |
| `pong` | none |

RoomView:
```json
{
  "code": "K7MQ2X",
  "you": "<playerId>",
  "hostId": "<playerId>",
  "status": "lobby" | "playing" | "roundOver" | "gameOver",
  "settings": { ...Settings },
  "round": 1,
  "players": [ { "id", "name", "seat", "connected", "cardCount", "out", "totalPenalty", "left" } ],
  "turnPlayerId": "<id>" | null,
  "turnDeadline": 1767000000000 | null,      // epoch ms
  "leadSuit": "S" | null,
  "trick": [ { "playerId", "card" } ],
  "wasteCount": 12,
  "isFirstTrick": true,
  "lastRound": null | { "finishOrder": ["<id>", ...], "bhabhiId": "<id>", "penalties": { "<id>": 3 } },
  "winnerId": null | "<id>",                 // set when gameOver: lowest total
  "takeRequest": null | { "from": "<id>", "to": "<id>" },  // pending take-cards request
  "canTakeFrom": null | "<id>",              // whose cards the viewer may ask to take now
  "locked": false                            // host locked the room
}
```
Every id in outbound messages is a **playerId = public id**: 10 random characters from the room-code alphabet, generated by the server when the seat is created. The client's `guestId` is a secret credential and is never sent to any client.

### REST
- `POST /api/rooms` → `201 {"code":"K7MQ2X"}` (6 chars from `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`)
- `GET /api/rooms/:code` → `200 {"exists":true,"playerCount":3,"status":"lobby","locked":false}` or `404`
- `POST /api/rooms` → `429 {"code":"RATE_LIMITED",...}` after 5 creations per client IP in a rolling 60 s; `503 {"code":"SERVER_FULL",...}` at 1000 live rooms. Client IP is the last `X-Forwarded-For` entry, else the socket peer.
- `GET /api/sounds` → contents of config/sounds.json
- `GET /healthz` → `200 ok`

## 5. Server behaviour
- Bind `0.0.0.0:${PORT:-8080}`. In-memory rooms: `Arc<RwLock<HashMap<String, Arc<Mutex<Room>>>>>`, all mutations of one room under its mutex (or a per-room actor task).
- Max 10 players per room; joining during `playing` only allowed for an existing guestId (rejoin), and not for a seat that left.
- One room per guestId: joining room B while seated in room A first leaves A (see `room:leave` rules). Re-opening an old link is a fresh join.
- Host = creator's first joiner; if host leaves (`room:leave`, or disconnect > 60 s) or is kicked, host passes to the first connected, non-left player by seat order (else the first remaining seat). If no seats remain the room is deleted.
- Leaving mid-round: the seat is `left` and auto-played after 500 ms per turn; pending take requests involving it are cancelled. When the round ends, left seats are removed after penalties are applied; if fewer than 3 seats remain the room is `gameOver` (winner = lowest total among the remaining).
- Ghost seats: a disconnected seat in lobby/roundOver/gameOver is removed after 2 minutes. Seats are never removed while playing.
- Idle rooms: a room with no connected players is deleted after 10 minutes (never-joined rooms included). Emptied rooms are deleted on the next sweep (every 15 s).
- Kick: the victim gets `KICKED`, is banned from that room, and cannot rejoin it.
- Lock: host-only; blocks new players, not seated ones.
- Env overrides (invalid or missing → default): `ROOM_IDLE_TTL_SECS`, `GHOST_TTL_SECS`, `CLEANUP_EVERY_SECS`, `ROOMS_PER_IP_PER_MIN`, `MAX_ROOMS`.
- Disconnected players keep their seat; turn timer auto-plays for them.
- Turn timer: if settings.turnSeconds > 0, after each turn change schedule auto-play at deadline (use a generation counter so stale timers are ignored).
- After a trick resolves, broadcast `trick:resolved` then wait 1200 ms before... NO — just broadcast immediately; the client animates.
- Round over → add penalties to totals, set lastRound; if any total >= targetPoints → `gameOver` with winnerId = lowest total (tie: earlier in finish order), else `roundOver`.
- Sounds: load `config/sounds.json` (path from env `SOUNDS_CONFIG`, default `config/sounds.json`). `soundId` is attached to `trick:resolved` only if: the play produced a Thulla result whose `from` is this player, the id exists, and (pack == "classic" OR settings.adultSounds).
- CORS permissive (dev). Logging with `tracing`.

## 6. Sounds config (`config/sounds.json`)
```json
[
  { "id": "fahhh",   "label": "FAHHH",    "file": "/sounds/fahhh.mp3",   "pack": "classic" },
  { "id": "yeahhh",  "label": "YEAAHHH",  "file": "/sounds/yeahhh.mp3",  "pack": "classic" },
  { "id": "aaagggg", "label": "AAAGGGG",  "file": "/sounds/aaagggg.mp3", "pack": "classic" },
  { "id": "tmkb",    "label": "T.M.K.B. (18+)", "file": "/sounds/tmkb.mp3", "pack": "adult" }
]
```
Placeholder clips are generated tones; the user replaces the mp3 files with real recordings.

## 7. Web app
- Routes: `/` (Create room → POST /api/rooms → navigate `/r/:code`), `/r/:code` (name screen if not joined → lobby → table → results).
- guestId: `crypto.randomUUID()` stored in localStorage `thulla.guestId`; name in `thulla.name`.
- WebSocket URL: `${location.protocol==='https:'?'wss':'ws'}://${location.host}/ws`. Auto-reconnect with backoff (1s→5s), re-send `room:join` on reconnect. Ping every 20 s.
- Vite dev server proxies `/api` and `/ws` to `http://localhost:8080`.
- Lobby: player list, copy-link button, WhatsApp share link (`https://wa.me/?text=`), host settings form (timer, target points, double deck, first card wins, draw rule for all, adult sounds), Start button (host, >= 3 players), kick buttons.
- Table: opponents around the top with name, card count, connected dot, out badge, penalty total; current trick in the centre; my hand at the bottom (cards not in `legal` disabled); turn indicator + countdown from turnDeadline.
- Sound bar: when it's my turn and none of my legal cards match leadSuit (i.e. I'm about to give a thulla, not first trick, not leading), show sound buttons (from `/api/sounds`, adult ones only if settings.adultSounds) + "No sound". Selected soundId is sent with `game:play`.
- On `trick:resolved` kind thulla: show a big banner "<from> → <winner>: THULLA!" for 2 s and play the sound (HTMLAudioElement, preloaded; unlocked on first user click). Mute toggle + volume saved in localStorage.
- Round/game results: finish order, penalties, Bhabhi highlighted, totals; host button "Next round" / "Rematch".
- Mobile-first, works at 360 px width. Cards rendered with CSS (rank + suit symbol, red for H/D).

## 8. Docker
- `apps/server/Dockerfile`: build context = repo root. cargo-chef stages, `cargo build --release -p thulla-server`, final `gcr.io/distroless/cc-debian12`, copies binary + `config/sounds.json`, `EXPOSE 8080`.
- `apps/web/Dockerfile`: build context = repo root. `node:22-alpine` + pnpm → `pnpm --filter web build`; final `nginx:alpine` with `deploy/nginx.conf`, serves `apps/web/dist`.
- `deploy/nginx.conf`: SPA fallback to index.html; proxy `/api/` and `/healthz` to `http://server:8080`; proxy `/ws` with Upgrade/Connection headers, read timeout 1h.
- `docker-compose.yml`: services `web` (ports `8080:80`), `server` (env PORT=8080, RUST_LOG=info), `redis:7-alpine` (reserved for later; server doesn't need it yet). Healthcheck not required in distroless.
