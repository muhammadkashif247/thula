import type { ClientMessage, ErrorCode, RoomView, ServerMessage } from '@thulla/shared-types';
import { useStore } from '../store';
import { playSound } from './sounds';

export interface JoinParams {
  code: string;
  name: string;
  guestId: string;
}

/** Errors that mean "stop retrying" at any time. */
const FATAL: ReadonlySet<ErrorCode> = new Set(['ROOM_NOT_FOUND', 'KICKED', 'OTHER_TAB']);
/** Errors that mean "stop retrying" only during the join handshake. */
const JOIN_FATAL: ReadonlySet<ErrorCode> = new Set(['ROOM_FULL', 'GAME_IN_PROGRESS', 'BAD_NAME']);
const PING_MS = 20_000;
/** No inbound traffic for this long means the connection is half-open (the server pongs every ping). */
const SILENT_MS = 45_000;
const WATCH_MS = 5_000;
/** Reconnect backoff: 1s, 2s, then 5s forever. */
const BACKOFF_MS = [1000, 2000, 5000];

function wsUrl(): string {
  const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
  return `${scheme}://${location.host}/ws`;
}

let current: ThullaSocket | null = null;
/** Pending round-end cat laugh; cleared when the socket shuts down. */
let catLaughTimer: ReturnType<typeof setTimeout> | null = null;

/** Everyone hears these: a player getting out plays 7 crore, the round's loser gets the cat laugh. */
function playRoundSounds(prev: RoomView | null, next: RoomView): void {
  if (!prev || prev.code !== next.code || prev.round !== next.round || prev.status !== 'playing') return;
  const roundEnded = next.status !== 'playing';
  const loser = roundEnded ? next.lastRound?.bhabhiId : undefined;
  const wasOut = new Set(prev.players.filter((p) => p.out).map((p) => p.id));
  if (next.players.some((p) => p.out && !wasOut.has(p.id) && p.id !== loser)) playSound('sat-crore');
  if (loser) {
    if (catLaughTimer !== null) clearTimeout(catLaughTimer);
    catLaughTimer = setTimeout(() => {
      catLaughTimer = null;
      playSound('cat-laugh');
    }, 1500); // after 7 crore finishes
  }
}

/** Sends through the currently active socket. Returns false if not connected. */
export function sendMessage(msg: ClientMessage): boolean {
  return current?.send(msg) ?? false;
}

export class ThullaSocket {
  private ws: WebSocket | null = null;
  private attempt = 0;
  private joined = false;
  private stopped = false;
  private lastInbound = 0;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private pingTimer: ReturnType<typeof setInterval> | null = null;
  private watchTimer: ReturnType<typeof setInterval> | null = null;

  constructor(private readonly join: JoinParams) {}

  private readonly onOnline = (): void => this.wake();
  private readonly onVisibility = (): void => {
    if (document.visibilityState === 'visible') this.wake();
  };

  start(): void {
    this.stopped = false;
    current = this;
    window.addEventListener('online', this.onOnline);
    document.addEventListener('visibilitychange', this.onVisibility);
    this.connect();
  }

  close(): void {
    this.shutdown();
    if (current === this) current = null;
  }

  send(msg: ClientMessage): boolean {
    const ws = this.ws;
    if (!ws || ws.readyState !== WebSocket.OPEN) return false;
    ws.send(JSON.stringify(msg));
    return true;
  }

  private connect(): void {
    // Nothing from the previous connection is trusted until the new room:state arrives.
    this.joined = false;
    useStore.getState().setConn('connecting');
    const ws = new WebSocket(wsUrl());
    this.ws = ws;

    ws.onopen = () => {
      if (this.ws !== ws) return;
      this.attempt = 0;
      this.lastInbound = Date.now();
      useStore.setState({ room: null, hand: [], legal: [] });
      useStore.getState().setConn('open');
      this.send({ type: 'room:join', payload: { ...this.join } });
      this.startHeartbeat();
    };

    ws.onmessage = (ev: MessageEvent<string>) => {
      if (this.ws !== ws) return;
      this.lastInbound = Date.now();
      let msg: ServerMessage;
      try {
        msg = JSON.parse(ev.data) as ServerMessage;
      } catch {
        return;
      }
      if (msg.type === 'room:state') {
        this.joined = true;
        playRoundSounds(useStore.getState().room, msg.payload);
      }
      if (msg.type === 'trick:resolved' && msg.payload.kind === 'thulla') {
        playSound(msg.payload.soundId);
      }
      if (msg.type === 'sound:played') playSound(msg.payload.soundId);
      useStore.getState().applyServerMessage(msg);
      if (msg.type === 'error') {
        const code = msg.payload.code;
        if (FATAL.has(code) || (!this.joined && JOIN_FATAL.has(code))) this.giveUp();
      }
    };

    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.drop(ws);
    };
  }

  /** Forgets a dead socket and schedules a reconnect unless we are stopped. */
  private drop(ws: WebSocket): void {
    if (this.ws !== ws) return;
    this.ws = null;
    this.stopHeartbeat();
    if (this.stopped) return;
    useStore.getState().setConn('closed');
    this.scheduleReconnect();
  }

  private scheduleReconnect(): void {
    if (this.reconnectTimer !== null) return;
    const delay = BACKOFF_MS[Math.min(this.attempt, BACKOFF_MS.length - 1)];
    this.attempt += 1;
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null;
      if (!this.stopped) this.connect();
    }, delay);
  }

  /** Reconnects now unless the current socket is already open. */
  private reconnectNow(): void {
    if (this.stopped || this.ws?.readyState === WebSocket.OPEN) return;
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    const stale = this.ws;
    this.ws = null;
    stale?.close();
    this.connect();
  }

  /** Treats a socket that has been silent too long as dead and closes it. */
  private watch(): void {
    const ws = this.ws;
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    if (Date.now() - this.lastInbound > SILENT_MS) {
      this.drop(ws);
      ws.close();
    }
  }

  /** Called when the device comes back online or the tab becomes visible. */
  private wake(): void {
    this.watch();
    this.reconnectNow();
  }

  private giveUp(): void {
    this.shutdown();
  }

  private shutdown(): void {
    this.stopped = true;
    window.removeEventListener('online', this.onOnline);
    document.removeEventListener('visibilitychange', this.onVisibility);
    this.stopHeartbeat();
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (catLaughTimer !== null) {
      clearTimeout(catLaughTimer);
      catLaughTimer = null;
    }
    const ws = this.ws;
    this.ws = null;
    ws?.close();
    useStore.getState().setConn('closed');
  }

  private startHeartbeat(): void {
    this.stopHeartbeat();
    this.pingTimer = setInterval(() => this.send({ type: 'ping' }), PING_MS);
    this.watchTimer = setInterval(() => this.watch(), WATCH_MS);
  }

  private stopHeartbeat(): void {
    if (this.pingTimer !== null) {
      clearInterval(this.pingTimer);
      this.pingTimer = null;
    }
    if (this.watchTimer !== null) {
      clearInterval(this.watchTimer);
      this.watchTimer = null;
    }
  }
}
