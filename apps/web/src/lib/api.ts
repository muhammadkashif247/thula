import type { CreateRoomResponse, RoomExistsResponse } from '@thulla/shared-types';

/** An HTTP failure with its status, so screens can show a friendly message per code. */
export class HttpError extends Error {
  constructor(readonly status: number) {
    super(`request failed: ${status}`);
  }
}

export async function createRoom(): Promise<string> {
  const res = await fetch('/api/rooms', { method: 'POST' });
  if (!res.ok) throw new HttpError(res.status);
  const body = (await res.json()) as CreateRoomResponse;
  return body.code;
}

/** Returns null when the room does not exist (404). */
export async function roomInfo(code: string): Promise<RoomExistsResponse | null> {
  const res = await fetch(`/api/rooms/${encodeURIComponent(code)}`);
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`room lookup failed: ${res.status}`);
  return (await res.json()) as RoomExistsResponse;
}
