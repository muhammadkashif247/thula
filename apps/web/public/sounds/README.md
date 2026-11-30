# Sound clips

These four `.mp3` files are placeholder tones generated with ffmpeg so the game
works out of the box. They are meant to be replaced with your own recordings.

| File | Used for |
|---|---|
| `fahhh.mp3` | "FAHHH" (classic pack) |
| `yeahhh.mp3` | "YEAAHHH" (classic pack) |
| `aaagggg.mp3` | "AAAGGGG" (classic pack) |
| `tmkb.mp3` | "T.M.K.B." (adult pack, shown only when adult sounds are on) |

## Replacing them

1. Record or export your clip as MP3.
2. Keep it under 2 seconds long.
3. Save it in this folder under the **same filename**, replacing the placeholder.
4. Rebuild the web app (`just build`, or `docker compose up --build`) so the new file is picked up.

Labels and which pack each clip belongs to are configured in `config/sounds.json`
at the repo root. Change them there if you add or rename clips.
