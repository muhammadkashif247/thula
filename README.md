# Thulla (Bhabhi) Online

A private, browser-based card game for friends. The host creates a room and shares
the link. Up to 10 friends join by typing a name, no signup needed.

Thulla (also called Bhabhi) is a trick-taking game where the player left holding
cards at the end is the **Bhabhi** and collects penalty points. First to the target
total loses the game.

## ⛔ MANDATORY RULE FOR AI AGENTS (Claude Code) — READ FIRST

**This is a hard rule. It overrides every other instruction, default, or habit. No exceptions.**

- **Opus is the director only.** It plans, writes instructions (briefs) for Haiku agents, and checks their results. Opus MUST NOT write code, edit files, write or run tests, or review code itself.
- **Haiku does ALL the labor.** Every development, testing, and code-review task MUST be done by a Haiku agent (`model: "haiku"`, `effort: "low"`).
- **NEVER use Sonnet or Opus agents for any work.** Not for coding, not for tests, not for review, not for "quick" fixes.
- **Separate agents per role, working as a team:** one Haiku agent develops, a *different* Haiku agent writes and runs the tests, and a *different* Haiku agent reviews the diff independently (the reviewer gets the code, not the developer's conclusions).
- Reason: Opus/Sonnet tokens are expensive and must not be wasted on labor.

## Quick start

### Option A: with `just` (local development)

Requires Rust (stable), Node 22 with pnpm (`corepack enable`), and [just](https://github.com/casey/just).

```sh
just dev        # runs the server on :8080 and the Vite dev server (usually :5173)
```

Open the URL Vite prints. Other recipes: `just dev-server`, `just dev-web`, `just test`, `just build`.

### Option B: without `just`

```sh
cargo run -p thulla-server           # terminal 1
pnpm install && pnpm --filter web dev  # terminal 2
```

### Option C: Docker

Requires Docker with Compose.

```sh
docker compose up --build
```

Then open **http://localhost:8080**. (`just up` does the same, `just down` stops it.)

## Deploy to Render (free)

The root `Dockerfile` builds one image that runs the Rust server and serves the React
app on the same port, so a single free Render web service is enough. `render.yaml`
describes that service.

To test the same image locally: `docker compose -f docker-compose.single.yml up --build`,
then open http://localhost:8080.

**Dashboard:**

1. Push this repo to GitHub.
2. In the Render Dashboard, click **New → Blueprint** and pick the repo. Render detects `render.yaml`.
3. Click **Apply**. Render builds the image and deploys. Later pushes to `main` deploy automatically.

**CLI alternative:**

```sh
brew install render
render login
render services create --help    # create the service from render.yaml (check flags for your CLI version)
render deploys create <service-id> --wait
```

**Free plan limits:**

- The service sleeps after 15 minutes without traffic. The first load after a sleep takes about a minute.
- Rooms live in server memory. A sleep or a redeploy ends every open game.

## Playing with friends outside your network

The game runs on your machine, so friends need a public address. Start the stack
(Docker or local) on port 8080 and expose it with a tunnel:

```sh
# Cloudflare Tunnel (no account needed for quick tunnels)
cloudflared tunnel --url http://localhost:8080

# or ngrok
ngrok http 8080
```

Copy the `https://...` URL the tool prints and share it. Friends open it, type a
name, and join your room. Keep your computer and the tunnel running while you play.

## Replacing the sounds

The "FAHHH"-style sound buttons are placeholder tones in `apps/web/public/sounds/`.
To use your own recordings, replace the files with the same names (`fahhh.mp3`,
`yeahhh.mp3`, `aaagggg.mp3`, `tmkb.mp3`), keep them under 2 seconds, and rebuild.
Labels and packs are configured in `config/sounds.json`. See
`apps/web/public/sounds/README.md` for details.

## House rules (summary)

- 3 to 10 players. A single 52-card deck, or two decks for 7+ players (or if double deck is on).
- The player holding the Ace of Spades must lead it first.
- Everyone must follow the lead suit if they can. A player who cannot is "giving a thulla".
- The highest card of the lead suit wins the trick. On a thulla, the winner picks up the whole trick.
- Round end: the last player with cards is the **Bhabhi**. Penalties: 1st place 0, 2nd place 1, Bhabhi 3, everyone else 2.
- The first trick of a round is special: thullas don't end it, and all cards go to waste afterwards.
- Two players left and a thulla is played: round ends immediately (shootout).
- Host settings: turn timer, target points, double deck, first card wins, draw rule for all, adult sounds.

The full rules are in `SPEC.md` section 2.

## Repo layout

```
apps/server/        Rust game server (Axum, tokio) + Dockerfile
apps/web/           React web app (Vite, TypeScript, Tailwind) + Dockerfile
crates/engine/      Pure Rust game rules (no I/O)
crates/protocol/    Shared serde message types for the WebSocket protocol
packages/shared-types/  TypeScript types mirroring the protocol
config/sounds.json  Sound clip configuration
deploy/nginx.conf   Nginx: serves the web app, proxies /api, /healthz and /ws
docker-compose.yml  web + server + redis (redis reserved for later)
justfile            Task runner recipes
SPEC.md             Build spec (source of truth)
```

## Tech stack

- **Backend:** Rust, Axum, tokio, serde, tracing. In-memory rooms.
- **Frontend:** React, Vite, TypeScript, Tailwind CSS.
- **Realtime:** JSON over WebSocket at `/ws`.
- **Deploy:** Docker (cargo-chef build, distroless server image; nginx web image), Docker Compose.
