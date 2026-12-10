# Token Speed Monitor

A floating mac app (Rust + egui) that watches live LLM generation and shows
**tokens per second in real time**, as a small water-bubble orb or an expanded
glass panel. Works with any provider that streams token counts into its local
pipe — **Ollama** and **Claude** bridges ship in `scripts/`.

![orb](docs/orb.png)

## Use it

Open `dist/Token Speed Monitor.app` (double-click, or
`open "dist/Token Speed Monitor.app"`). The orb floats always-on-top:

- **click the orb** → expand to the full panel (rate, sparkline, totals, controls)
- **drag the orb** (or the panel body) to move the window anywhere
- **▶ / ❚❚** pause & resume the clock, **↺** reset, **◉** collapse to orb, **×** quit
- want it on another desktop (Space)? right-click its **Dock icon → Options →
  Assign To → All Desktops** (or a specific one) — the orb stays always-on-top there

## Live token counts — no setup needed

Out of the box the app watches your machine itself:

- **Ollama** — tails `~/.ollama/logs/server.log` and counts generated tokens
  from the server's own per-task counters (model name from the local API)
- **Claude Code** — tails the newest session transcript under
  `~/.claude/projects/` and counts per-message output tokens

So the orb lights up whenever either is generating, with no bridge running.
The bridge below is for other/custom providers:

The app listens on `127.0.0.1:47653`. The bridge streams one line protocol:

```
#model\t<provider>\t<model>   -> what to show in the panel
<number>                      -> token delta (negative numbers correct the total)
```

Run a bridge next to whatever you are generating:

```sh
# via the Claude CLI (headless stream-json, auth from the keychain)
./scripts/token-speed-bridge claude "your prompt here"

# via a local Ollama server
./scripts/token-speed-bridge ollama robit/qwen4-35b-a3b-obliterated:latest "your prompt"
./scripts/token-speed-bridge ollama "" "your prompt"   # server default model
```

Token counts are estimated from streamed text (~4 chars/token) while generation
is in flight and corrected to the provider's exact usage totals when they
arrive, so the final number is exact.

## Dev / build

```sh
cargo build --release          # the app itself
scripts/build-app.sh           # rebuild + assemble dist/Token Speed Monitor.app
cargo run -- --simulate        # fake token stream, for UI work
cargo run -- --panel           # start expanded
```

The UI is painted manually with `egui::Painter` (no egui widgets): egui's
row layout adds large phantom spacing in frameless transparent windows, so
every pixel — orb, sparkline, icons — is drawn with explicit coordinates.