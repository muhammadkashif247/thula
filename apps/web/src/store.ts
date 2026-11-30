import { create } from 'zustand';
import type { Card, ChatMessage, ErrorPayload, RoomView, RoundResult, ServerMessage } from '@thulla/shared-types';
import { sortCards } from './lib/cards';

export type ConnStatus = 'idle' | 'connecting' | 'open' | 'closed';

/** A chat line plus the client's receipt time (the server clock may be wrong on a phone). */
export interface ChatLine extends ChatMessage {
  receivedAt: number;
}

/** A floating emoji or sound reaction. `text` is the emoji, or the sound id. `at` is client receipt time. */
export interface Reaction {
  playerId: string;
  text: string;
  kind: 'emoji' | 'sound';
  at: number;
}

const REACTION_LIMIT = 30;

/** A THULLA trick event, with a sequence id so the UI can re-trigger its banner. */
export interface ThullaEvent extends RoundResult {
  seq: number;
}

interface GameState {
  conn: ConnStatus;
  room: RoomView | null;
  hand: Card[];
  legal: Card[];
  lastTrick: RoundResult | null;
  thullaEvent: ThullaEvent | null;
  error: ErrorPayload | null;
  /** increments on every error so toasts re-appear for repeated errors */
  errorSeq: number;
  eventSeq: number;
  /** last 50 in-room chat lines, newest last; not stored server-side */
  chat: ChatLine[];
  chatSeq: number;
  /** last 30 emoji and sound reactions, newest last */
  reactions: Reaction[];
  /** set when the server confirmed this player left; RoomPage navigates Home */
  leftRoom: boolean;
  setConn: (conn: ConnStatus) => void;
  applyServerMessage: (msg: ServerMessage) => void;
  reset: () => void;
}

const initial = {
  conn: 'idle' as ConnStatus,
  room: null,
  hand: [] as Card[],
  legal: [] as Card[],
  lastTrick: null,
  thullaEvent: null,
  error: null,
  errorSeq: 0,
  eventSeq: 0,
  chat: [] as ChatLine[],
  chatSeq: 0,
  reactions: [] as Reaction[],
  leftRoom: false,
};

export const useStore = create<GameState>()((set, get) => ({
  ...initial,

  setConn: (conn) => set({ conn }),

  applyServerMessage: (msg) => {
    const addReaction = (r: Reaction) => set({ reactions: [...get().reactions, r].slice(-REACTION_LIMIT) });

    switch (msg.type) {
      case 'room:state':
        set({ room: msg.payload });
        break;
      case 'hand:update':
        set({ hand: sortCards(msg.payload.hand), legal: msg.payload.legal });
        break;
      case 'trick:resolved': {
        const seq = get().eventSeq + 1;
        set({
          lastTrick: msg.payload,
          eventSeq: seq,
          thullaEvent: msg.payload.kind === 'thulla' ? { ...msg.payload, seq } : get().thullaEvent,
        });
        break;
      }
      case 'error':
        set({ error: msg.payload, errorSeq: get().errorSeq + 1 });
        break;
      case 'chat:message':
        set({
          chat: [...get().chat, { ...msg.payload, receivedAt: Date.now() }].slice(-50),
          chatSeq: get().chatSeq + 1,
        });
        break;
      case 'emoji':
        addReaction({ playerId: msg.payload.playerId, text: msg.payload.emoji, kind: 'emoji', at: Date.now() });
        break;
      case 'sound:played':
        addReaction({ playerId: msg.payload.playerId, text: msg.payload.soundId, kind: 'sound', at: Date.now() });
        break;
      case 'room:left':
      case 'pong':
        break;
    }
  },

  reset: () => set({ ...initial }),
}));
