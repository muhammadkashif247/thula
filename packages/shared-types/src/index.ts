// Hand-written wire types mirroring SPEC.md sections 3, 4 and 6.
// Keep in sync with crates/protocol and config/sounds.json.

export type Suit = 'S' | 'H' | 'D' | 'C';

export interface Card {
  suit: Suit;
  /** 2..=14, 14 = Ace */
  rank: number;
  /** 0 or 1 — distinguishes twin cards in a double deck */
  deck: number;
}

export interface Settings {
  /** 0 = off; allowed 0, 7, 15, 30, 60 (default 15) */
  turnSeconds: number;
  /** default 6 */
  targetPoints: number;
  /** default false (forced on at 7+ players) */
  doubleDeck: boolean;
  /** default true */
  firstCardWins: boolean;
  /** default false */
  drawRuleForAll: boolean;
  /** default false (engine ignores it) */
  adultSounds: boolean;
}

export type TrickKind = 'clean' | 'thulla' | 'firstTrick';

export type RoomStatus = 'lobby' | 'playing' | 'roundOver' | 'gameOver';

export interface PlayerView {
  id: string;
  name: string;
  seat: number;
  connected: boolean;
  cardCount: number;
  out: boolean;
  totalPenalty: number;
  /** seat left the room mid-game; auto-played until the round ends */
  left: boolean;
}

export interface TrickPlay {
  playerId: string;
  card: Card;
}

export interface LastRound {
  finishOrder: string[];
  bhabhiId: string;
  /** keyed by playerId */
  penalties: Record<string, number>;
}

export interface RoomView {
  code: string;
  /** the client's own playerId (guestId) */
  you: string;
  hostId: string;
  status: RoomStatus;
  settings: Settings;
  round: number;
  players: PlayerView[];
  turnPlayerId: string | null;
  /** epoch ms */
  turnDeadline: number | null;
  leadSuit: Suit | null;
  trick: TrickPlay[];
  wasteCount: number;
  isFirstTrick: boolean;
  lastRound: LastRound | null;
  /** set when gameOver: lowest total */
  winnerId: string | null;
  /** pending "take cards" request (playerIds) */
  takeRequest: TakeRequestView | null;
  /** playerId whose cards the viewing player may ask to take now */
  canTakeFrom: string | null;
  /** host locked the room: new players cannot join */
  locked: boolean;
}

export interface TakeRequestView {
  from: string;
  to: string;
}

export interface RoundResult {
  kind: TrickKind;
  fromPlayer: string | null;
  winner: string;
  soundId: string | null;
  /** every card of the finished trick, in play order */
  cards: TrickPlay[];
}

export type ErrorCode =
  | 'ROOM_NOT_FOUND'
  | 'ROOM_FULL'
  | 'GAME_IN_PROGRESS'
  | 'BAD_NAME'
  | 'NOT_HOST'
  | 'NOT_YOUR_TURN'
  | 'ILLEGAL_CARD'
  | 'NOT_ENOUGH_PLAYERS'
  | 'BAD_REQUEST'
  | 'KICKED'
  | 'OTHER_TAB'
  | 'ROOM_LOCKED'
  | 'RATE_LIMITED'
  | 'SERVER_FULL';

export interface ErrorPayload {
  code: ErrorCode;
  message: string;
}

/** In-room chat line. `playerId` is the sender; `at` is epoch ms. */
export interface ChatMessage {
  playerId: string;
  text: string;
  at: number;
}

/** Client -> Server. Every message is { type, payload }. */
export type ClientMessage =
  | { type: 'room:join'; payload: { code: string; name: string; guestId: string } }
  | { type: 'room:settings'; payload: { settings: Settings } }
  | { type: 'game:start'; payload?: undefined }
  | { type: 'game:play'; payload: { card: Card; soundId?: string | null } }
  | { type: 'room:kick'; payload: { playerId: string } }
  | { type: 'room:leave'; payload?: undefined }
  | { type: 'room:lock'; payload: { locked: boolean } }
  | { type: 'take:request'; payload?: undefined }
  | { type: 'take:answer'; payload: { accept: boolean } }
  | { type: 'chat:send'; payload: { text: string } }
  | { type: 'emoji:send'; payload: { emoji: string } }
  | { type: 'sound:play'; payload: { soundId: string } }
  | { type: 'ping'; payload?: undefined };

/** Server -> Client. Every message is { type, payload }. */
export type ServerMessage =
  | { type: 'room:state'; payload: RoomView }
  | { type: 'hand:update'; payload: { hand: Card[]; legal: Card[] } }
  | { type: 'trick:resolved'; payload: RoundResult }
  | { type: 'error'; payload: ErrorPayload }
  | { type: 'chat:message'; payload: ChatMessage }
  | { type: 'emoji'; payload: { playerId: string; emoji: string } }
  | { type: 'sound:played'; payload: { playerId: string; soundId: string } }
  | { type: 'room:left'; payload?: undefined }
  | { type: 'pong'; payload?: undefined };

/** Section 6: config/sounds.json entry, served by GET /api/sounds */
export interface SoundDef {
  id: string;
  label: string;
  file: string;
  pack: 'classic' | 'adult';
}

/** GET /api/rooms/:code */
export interface RoomExistsResponse {
  exists: true;
  playerCount: number;
  status: RoomStatus;
  locked: boolean;
}

/** POST /api/rooms */
export interface CreateRoomResponse {
  code: string;
}
