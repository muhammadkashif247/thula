import type { ClientMessage, ErrorCode, ServerMessage } from '@thulla/shared-types';
import { useStore } from '../store';
import { playSound } from './sounds';

export interface JoinParams {
  code: string;
  name: string;
  guestId: string;
}

/** Errors during the join handshake that mean "stop retrying". */
const JOIN_FATAL: ReadonlySet<ErrorCode> = new Set(['ROOM_NOT_FOUND', 'ROOM_FULL', 'GAME_IN_PROGRESS', 'BAD_NAME']);
const PING_MS = 20_000;
/** Reconnect backoff: 1s, 2s, then 5s forever. */
const BACKOFF_MS = [1000, 2000, 5000];

function wsUrl(): string {
  const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
  return `${scheme}://${location.host}/ws`;
}

let current: ThullaSocket | null = null;

/** Sends through the currently active socket. Returns false if not connected. */
export function sendMessage(msg: ClientMessage): boolean {
  return current?.send(msg) ?? false;
}

export class ThullaSocket {
  private ws: WebSocket | null = null;
  private attempt = 0;
  private joined = false;
  private stopped = false;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private pingTimer: ReturnType<typeof setInterval> | null = null;

  constructor(private readonly join: JoinParams) {}

  start(): void {
    this.stopped = false;
    current = this;
    this.connect();
  }

  close(): void {
    this.stopped = true;
    this.clearTimers();
    const ws = this.ws;
    this.ws = null;
    ws?.close();
    if (current === this) current = null;
    useStore.getState().setConn('closed');
  }

  send(msg: ClientMessage): boolean {
    const ws = this.ws;
    if (!ws || ws.readyState !== WebSocket.OPEN) return false;
    ws.send(JSON.stringify(msg));
    return true;
  }

  private connect(): void {
    useStore.getState().setConn('connecting');
    const ws = new WebSocket(wsUrl());
    this.ws = ws;

    ws.onopen = () => {
      if (this.ws !== ws) return;
      this.attempt = 0;
      useStore.getState().setConn('open');
      this.send({ type: 'room:join', payload: { ...this.join } });
      this.clearPing();
      this.pingTimer = setInterval(() => this.send({ type: 'ping' }), PING_MS);
    };

    ws.onmessage = (ev: MessageEvent<string>) => {
      if (this.ws !== ws) return;
      let msg: ServerMessage;
      try {
        msg = JSON.parse(ev.data) as ServerMessage;
      } catch {
        return;
      }
      if (msg.type === 'room:state') this.joined = true;
      if (msg.type === 'trick:resolved' && msg.payload.kind === 'thulla') {
        playSound(msg.payload.soundId);
      }
      useStore.getState().applyServerMessage(msg);
      if (msg.type === 'error' && !this.joined && JOIN_FATAL.has(msg.payload.code)) {
        this.giveUp();
      }
    };

    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      this.clearPing();
      if (this.stopped) return;
      useStore.getState().setConn('closed');
      const delay = BACKOFF_MS[Math.min(this.attempt, BACKOFF_MS.length - 1)];
      this.attempt += 1;
      this.reconnectTimer = setTimeout(() => {
        this.reconnectTimer = null;
        if (!this.stopped) this.connect();
      }, delay);
    };
  }

  private giveUp(): void {
    this.stopped = true;
    this.clearTimers();
    const ws = this.ws;
    this.ws = null;
    ws?.close();
    useStore.getState().setConn('closed');
  }

  private clearPing(): void {
    if (this.pingTimer !== null) {
      clearInterval(this.pingTimer);
      this.pingTimer = null;
    }
  }

  private clearTimers(): void {
    this.clearPing();
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
  }
}
