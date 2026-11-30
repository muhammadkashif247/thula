# Sound clips

These `.mp3` files are the meme clips used for thulla calls. They are generated
from the raw recordings in `raw-sounds/` (kept out of git) by
`scripts/process-sounds.sh`, which trims silence, caps each clip at 3 seconds,
normalises loudness and encodes mono 44.1 kHz MP3 at 96 kbps.

| File | Label | Pack |
|---|---|---|
| `fahhh.mp3` | FAHHH | classic |
| `yeahhh.mp3` | YEAAHHH | classic |
| `aaagggg.mp3` | AAAAAA | classic |
| `sat-crore.mp3` | 7 CRORE! | classic |
| `ab-tu-gaya.mp3` | Ab tu gaya beta | classic |
| `khali-beth.mp3` | Khali beth beth ke | classic |
| `puneet.mp3` | Puneet! | classic |
| `chaate.mp3` | Itne chaate marunga | classic |
| `thik-ha.mp3` | Theek hai | classic |
| `anime-ahh.mp3` | Anime AHH | classic |
| `cat-laugh.mp3` | Cat laugh | classic |
| `fart.mp3` | Fart | classic |
| `tmkb.mp3` | T.M.K.B. (18+) | adult, shown only when adult sounds are on |

## Changing clips

1. Put the raw file in `raw-sounds/`.
2. Add or change its row in `CLIPS` in `scripts/process-sounds.sh`.
3. Run `scripts/process-sounds.sh`. It prints duration, size and loudness for each clip.
4. Keep `config/sounds.json` in step with the ids, labels and packs.
5. Rebuild the web app (`just build`, or `docker compose up --build`).
