import type { CreateRoomResponse, RoomExistsResponse } from '@thulla/shared-types';

export async function createRoom(): Promise<string> {
  const res = await fetch('/api/rooms', { method: 'POST' });
  if (!res.ok) throw new Error(`create room failed: ${res.status}`);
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
