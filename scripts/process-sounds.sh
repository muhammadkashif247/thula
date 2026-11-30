#!/usr/bin/env bash
# Turn the raw meme clips in raw-sounds/ into web-ready MP3s in
# apps/web/public/sounds/.
#
# Per clip:
#   1. trim leading/trailing silence (threshold -45 dB)
#   2. if longer than MAX_SECONDS, cut at the latest natural pause that starts
#      between MIN_CUT and MAX_SECONDS (falls back to a hard cut at MAX_SECONDS)
#   3. 30 ms fade-in, 120 ms fade-out
#   4. loudness-normalise to I=-16 LUFS, TP=-1.5 dBTP (single pass)
#   5. mono, 44.1 kHz, MP3 96 kbps
#
# Output names are the ids in config/sounds.json. Any other *.mp3 left in the
# output folder is removed so the folder always matches the processed set.
#
# Requires ffmpeg and ffprobe. Override the folders with RAW_DIR / OUT_DIR.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RAW_DIR="${RAW_DIR:-$ROOT/raw-sounds}"
OUT_DIR="${OUT_DIR:-$ROOT/apps/web/public/sounds}"

MAX_SECONDS=3.0
MIN_CUT=1.2
TRIM_DB=-45
PAUSE_DB=-30
PAUSE_MIN=0.08
# loudnorm/ebur128 need roughly 400 ms of audio to measure; shorter clips get
# trailing silence so their level is measured correctly.
MIN_LEN=0.8
FADE_IN=0.03
FADE_OUT=0.12

# raw file|id|label|pack (order matches config/sounds.json)
CLIPS=(
  "fahhh_KcgAXfs.mp3|fahhh|FAHHH|classic"
  "yeahhhh.mp3|yeahhh|YEAAHHH|classic"
  "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-e-lutador.mp3|aaagggg|AAAAAA|classic"
  "7-crore-amitabh-baccan.mp3|sat-crore|7 CRORE!|classic"
  "ab-tu-gaya-beta-ab-dekh-tu-puneet.mp3|ab-tu-gaya|Ab tu gaya beta|classic"
  "khali-beth-beth-ke-puneet.mp3|khali-beth|Khali beth beth ke|classic"
  "puneet.mp3|puneet|Puneet!|classic"
  "saale-itne-chaate-marunga-puneet-superstar.mp3|chaate|Itne chaate marunga|classic"
  "thik-ha.mp3|thik-ha|Theek hai|classic"
  "anime-ahh.mp3|anime-ahh|Anime AHH|classic"
  "cat-laugh-meme-1.mp3|cat-laugh|Cat laugh|classic"
  "dry-fart.mp3|fart|Fart|classic"
  "ma-ka-bhosda-aag.mp3|tmkb|T.M.K.B. (18+)|adult"
)

for tool in ffmpeg ffprobe; do
  command -v "$tool" >/dev/null || { echo "error: $tool is required" >&2; exit 1; }
done
[[ -d "$RAW_DIR" ]] || { echo "error: raw folder not found: $RAW_DIR" >&2; exit 1; }
mkdir -p "$OUT_DIR"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

duration() {
  ffprobe -v error -show_entries format=duration -of csv=p=0 "$1"
}

# Prints the latest silence start in [MIN_CUT, MAX_SECONDS] of $1, or nothing.
pause_cut() {
  ffmpeg -hide_banner -nostats -i "$1" \
    -af "silencedetect=noise=${PAUSE_DB}dB:d=${PAUSE_MIN}" -f null - 2>&1 |
    sed -n 's/.*silence_start: \([0-9.]*\).*/\1/p' |
    awk -v lo="$MIN_CUT" -v hi="$MAX_SECONDS" '$1 >= lo && $1 <= hi { c = $1 } END { if (c != "") print c }'
}

# Integrated loudness and true peak of an MP3, e.g. "-16.0 -1.6".
measure() {
  local log
  log="$(ffmpeg -hide_banner -nostats -i "$1" -af ebur128=peak=true -f null - 2>&1)"
  local lufs tp
  lufs="$(printf '%s\n' "$log" | awk '/^ *I: /{v=$2} END{print v}')"
  tp="$(printf '%s\n' "$log" | awk '/Peak:/{v=$2} END{print v}')"
  echo "$lufs $tp"
}

REPORT=()
produced=()

for entry in "${CLIPS[@]}"; do
  IFS='|' read -r raw id label pack <<<"$entry"
  src="$RAW_DIR/$raw"
  dst="$OUT_DIR/$id.mp3"
  if [[ ! -f "$src" ]]; then
    echo "error: missing raw clip: $src" >&2
    exit 1
  fi
  in_dur="$(duration "$src")"

  trimmed="$WORK/$id.trim.wav"
  ffmpeg -hide_banner -loglevel error -y -i "$src" \
    -af "silenceremove=start_periods=1:start_threshold=${TRIM_DB}dB:start_silence=0.02,areverse,silenceremove=start_periods=1:start_threshold=${TRIM_DB}dB:start_silence=0.02,areverse" \
    -ac 1 -ar 44100 "$trimmed"

  trim_dur="$(duration "$trimmed")"
  cut="$trim_dur"
  how="whole clip"
  if awk -v d="$trim_dur" -v m="$MAX_SECONDS" 'BEGIN{exit !(d > m)}'; then
    pause="$(pause_cut "$trimmed")"
    if [[ -n "$pause" ]]; then
      cut="$pause"
      how="cut at pause ${pause}s"
    else
      cut="$MAX_SECONDS"
      how="hard cut at ${MAX_SECONDS}s"
    fi
  fi
  fade_st="$(awk -v c="$cut" -v f="$FADE_OUT" 'BEGIN{printf "%.3f", c - f}')"

  tmp_mp3="$WORK/$id.mp3"
  ffmpeg -hide_banner -loglevel error -y -i "$trimmed" \
    -af "atrim=end=${cut},afade=t=in:st=0:d=${FADE_IN},afade=t=out:st=${fade_st}:d=${FADE_OUT},apad=whole_dur=${MIN_LEN},loudnorm=I=-16:TP=-1.5:LRA=11" \
    -ac 1 -ar 44100 -codec:a libmp3lame -b:a 96k "$tmp_mp3"

  mv -f "$tmp_mp3" "$dst"
  produced+=("$id.mp3")

  out_dur="$(duration "$dst")"
  size_kb="$(awk -v b="$(stat -c %s "$dst")" 'BEGIN{printf "%.1f", b/1024}')"
  read -r lufs tp <<<"$(measure "$dst")"
  if awk -v s="$size_kb" 'BEGIN{exit !(s >= 60)}'; then
    echo "error: $id.mp3 is ${size_kb} KB, over the 60 KB limit" >&2
    exit 1
  fi
  REPORT+=("$(printf '%-11s %-22s %6.2f s -> %5.2f s  %6s KB  %6s LUFS  TP %6s  (%s, %s)' \
    "$id" "$label" "$in_dur" "$out_dur" "$size_kb" "$lufs" "$tp" "$how" "$pack")")
done

# Remove stale output from earlier runs or removed clips.
for existing in "$OUT_DIR"/*.mp3; do
  [[ -e "$existing" ]] || continue
  name="$(basename "$existing")"
  keep=0
  for p in "${produced[@]}"; do [[ "$p" == "$name" ]] && keep=1; done
  if [[ $keep -eq 0 ]]; then
    rm -f "$existing"
    echo "removed stale $name"
  fi
done

printf '\n%-11s %-22s %-22s %-10s %-12s %-14s %s\n' ID LABEL DURATION SIZE LOUDNESS PEAK NOTE
for line in "${REPORT[@]}"; do echo "$line"; done
echo
echo "Wrote ${#produced[@]} clips to $OUT_DIR"
