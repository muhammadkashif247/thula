# Room lifecycle edge cases

Source: rooms contract (room lifecycle & privacy). Each line: ID, scenario, expected result, covering test.
Rust tests: `apps/server/tests/lifecycle.rs` (`cargo test -p thulla-server --test lifecycle`).
Browser tests: `apps/web/e2e/rooms.mjs` (UI names in brackets).

## Idle cleanup and room lifetime

1. E1. Room created, nobody ever joins. Alive before idle_ttl, deleted after it. Test: `e01_never_joined_room_deleted_after_idle`
2. E2. Creator joins then disconnects. Room alive shortly after, deleted idle_ttl after the disconnect. Test: `e02_creator_disconnect_deletes_room_after_idle`
3. E3. A connected player keeps the room alive past idle_ttl. Test: `e03_connected_player_keeps_room_alive`
4. E4. Reconnect before idle_ttl resets the idle clock. Room survives the original deadline. Test: `e04_reconnect_before_idle_resets_clock`
5. E5. Finished game (gameOver) and everyone gone. Room deleted. Test: `e05_finished_game_everyone_gone_deleted`
6. E6. Deleted room: GET returns 404, and room:join returns ROOM_NOT_FOUND. Test: `e06_deleted_room_is_404_and_join_not_found`
33. E33. Everyone disconnects mid-game. Room alive right after, deleted after idle_ttl. Test: `e33_everyone_disconnects_mid_game_deleted_after_idle`

## One room per player

7. E7. Lobby player joins room B while in lobby A. Removed from A; A's other players get a state without them. Test: `e07_joining_room_b_removes_player_from_lobby_a`
8. E8a. Host of A joins B. A's host passes to the next connected player. Test: `e08a_host_moving_to_room_b_passes_host_in_a`
9. E8b. Host of A (A otherwise empty) joins B. A is deleted. Test: `e08b_emptied_room_a_deleted_when_host_moves`
10. E9. Mid-game player in A joins B. In A they show `left: true` mid-round, and they are removed at round end. Test: `e09_mid_game_move_marks_left_then_removed_at_round_end`
11. E10a. After moving to B, joining A again in lobby is a fresh join and succeeds. Test: `e10a_rejoining_old_lobby_is_a_fresh_join`
12. E10b. After moving to B, joining A while A is playing gets GAME_IN_PROGRESS. Test: `e10b_moved_player_refused_while_old_room_plays`

## Privacy (guestId secrecy, public ids)

13. E11. Across a short game plus chat, emoji, sound, and a rejected join, no frame received by any client contains any guestId. Test: `e11_no_guest_id_in_any_frame`
14. E12. room:join with another player's public id as guestId creates a new seat and does not take theirs. Test: `e12_other_players_public_id_as_guest_creates_new_seat`
15. E13. GET /api/rooms/:code returns exactly exists, playerCount, status, locked. Test: `e13_rest_room_view_has_only_four_fields`

## Leave

16. E14. Lobby leave: leaver gets room:left, others lose the seat. Test: `e14_lobby_leave_removes_seat_and_confirms_to_leaver`
17. E15. Last player leaves: room deleted. Test: `e15_last_player_leaving_deletes_room`
18. E16. Host leaves: host passes to the first connected player. Test: `e16_host_leaving_passes_host_to_first_connected`
19. E17. Mid-game leave: seat shows left, the round completes (auto-play), seat removed at round end. Test: `e17_mid_game_leave_autoplays_and_removes_seat_after_round`
20. E18. Mid-game leave leaves fewer than 3 seats at round end: gameOver, winnerId is a remaining seat. Test: `e18_leave_mid_game_below_three_is_game_over`
21. E19. room:leave when not in a room: BAD_REQUEST. Test: `e19_leave_without_room_is_bad_request`

## Ghost seats

22. E20a. Disconnected lobby seat removed after ghost_ttl. Test: `e20a_lobby_ghost_removed_after_ghost_ttl`
23. E20b. Reconnect before ghost_ttl keeps the same seat. Test: `e20b_reconnect_before_ghost_ttl_keeps_seat`
24. E21. Disconnected seat is not removed while playing; reconnect gets the same public id. Test: `e21_disconnected_seat_kept_while_playing`
25. E22. Ghost removal frees a slot in a 10-player room (11th join is ROOM_FULL before, succeeds after). Test: `e22_ghost_removal_frees_slot_in_full_room`

## Kick and lock

26. E23. Kicked player gets KICKED on the socket, rejoining the same room gets KICKED, joining another room works. Test: `e23_kicked_player_rejoin_refused_other_rooms_fine`
27. E24. Kicked socket never later receives OTHER_TAB. Test: `e24_kicked_socket_gets_no_other_tab`
28. E25. Host locks: new guest gets ROOM_LOCKED, seated player reconnects fine, unlock lets joins through. `locked` shows in state and GET. Test: `e25_lock_blocks_new_joins_not_seated_players`
29. E26. Non-host room:lock gets NOT_HOST and the lock is unchanged. Test: `e26_non_host_cannot_lock`
30. X01. Kick during playing is rejected with GAME_IN_PROGRESS; the target stays seated. Test: `x01_kick_during_playing_is_rejected`

## REST limits

31. E27. 6th POST /api/rooms within 60 s from one IP gets 429 RATE_LIMITED. Last X-Forwarded-For entry decides the IP; a different IP is unaffected. Test: `e27_rate_limit_per_ip_uses_last_forwarded_entry`
32. E28. Live rooms at max_rooms: POST gets 503 SERVER_FULL. Test: `e28_global_cap_returns_server_full`

## Identity, codes, names, joins during play

33. E29. Same guestId on a second connection takes the seat; old socket gets OTHER_TAB; no duplicate seat. Test: `e29_same_guest_second_connection_takes_seat_old_gets_other_tab`
34. E30. Room code lookup ignores case and surrounding spaces (REST and room:join). Test: `e30_room_code_case_insensitive_and_trimmed`
35. E31. Empty name and 17-character name are BAD_NAME; the same socket can then join with a 16-character name. Test: `e31_bad_names_rejected`
36. E32a. New guest joining while playing gets GAME_IN_PROGRESS. Test: `e32a_new_guest_refused_while_playing`
37. E32b. New guest joining during roundOver is allowed. Test: `e32b_new_guest_may_join_during_round_over`

## Robustness (extras)

38. X02. Malformed JSON and unknown message types return errors but do not drop the socket; a later room:join on the same socket works. Test: `x02_malformed_and_unknown_messages_keep_socket_alive`

## Not automated here

- Web toasts, Leave confirm, lock badge, friendly error screens, and "Left" seat label: covered by `apps/web/e2e/rooms.mjs` (not run in this pass).
- Exact chat/emoji rate-limit behaviour, and whether a disconnected (non-left) seat stalls the table during play: not pinned by the contract, so no test asserts it.
- Config env overrides (`Limits::from_env`): not in the contract's test scope here.
