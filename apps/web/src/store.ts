import { create } from 'zustand';
import type { Card, ErrorPayload, RoomView, RoundResult, ServerMessage } from '@thulla/shared-types';
import { sortCards } from './lib/cards';

export type ConnStatus = 'idle' | 'connecting' | 'open' | 'closed';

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
};

export const useStore = create<GameState>()((set, get) => ({
  ...initial,

  setConn: (conn) => set({ conn }),

  applyServerMessage: (msg) => {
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
      case 'pong':
        break;
    }
  },

  reset: () => set({ ...initial }),
}));
