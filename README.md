# MonkeyReference V2

A desktop auto-typing tool that simulates realistic human typing — complete with natural speed variation, typos, and pauses. Paste your text, configure the behavior, and let it type into any application.

Built with Tauri (Rust) + TypeScript.

## Features

### Realistic Typing Simulation

- **Variable speed**: Set a min and max WPM range. Each keystroke picks a random speed within that range, so it never looks robotic.
- **Speed presets**: Quick buttons for Slow (20–40 WPM), Medium (50–80 WPM), and Fast (90–130 WPM).
- **Sentence pauses**: After typing `.`, `!`, or `?`, the typer pauses for 3–7 seconds — like a real person finishing a thought.

### Mistyping

The app can intentionally make typos to look more human:

- **Configurable chance**: 0–35% (default 10%).
- **QWERTY-aware mistakes**: When a mistype triggers, it types a neighboring key on the QWERTY layout (e.g., pressing `s` instead of `a`).
- **Self-correction**: After the wrong key, it pauses (150–600ms), backspaces, pauses again (50–150ms), then types the correct character.
- Only triggers on alphabetic characters — punctuation and numbers are always typed correctly.

### Controls

- **Start**: Begins typing into whatever window has focus.
- **Pause / Resume**: Pause mid-text. While paused, you can edit the text or reposition the caret. Resuming shows a 3-2-1 countdown before continuing.
- **Stop**: Cancels typing entirely.
- **Auto-pause on focus**: If you click back into the MonkeyReference window while it's typing, it automatically pauses so it doesn't type into itself.

### Caret Positioning

Place a `^` character anywhere in your text to mark where typing should begin. Everything before the `^` is skipped. This lets you resume from a specific point or skip pasted headers.

### Markdown Formatting

The **Format** button strips common markdown syntax from your text before typing:
- Bold markers (`**`, `__`)
- Code blocks (backticks)
- Headings (`#`)
- Links (`[text](url)` → `text`)

### Progress Tracking

- Real-time progress bar with percentage.
- Status indicator showing current state: Ready, Starting in 3..., Typing, Paused, Done, Stopped.

## Settings

| Setting | Range | Default |
|---------|-------|---------|
| Min WPM | 10–200 | 50 |
| Max WPM | 10–200 | 80 |
| Mistype Chance | 0–35% | 10% |

## Platform Notes

### macOS
Requires **Accessibility permission**. The app detects this on launch and shows a banner with a button to open System Settings if permission isn't granted.

### Windows
May need to **Run as Administrator** if the target application is running elevated.

### Linux
Same as Windows — no special system permission required.

## Building

### Prerequisites

- [Node.js](https://nodejs.org/)
- [Rust](https://rustup.rs/)
- **Windows**: Visual Studio C++ Build Tools ("Desktop development with C++" workload)
- **macOS**: Xcode Command Line Tools

### Development

```bash
npm install
npm run tauri dev
```

### Production Build

```bash
npm install
npm run tauri build
```

Outputs are in `src-tauri/target/release/bundle/`:
- **Windows**: `.exe` and `.msi` installer
- **macOS**: `.dmg` and `.app`
- **Linux**: `.deb` and `.AppImage`

## Tech Stack

- **Frontend**: Vanilla TypeScript, Vite, custom CSS (dark theme)
- **Backend**: Rust (Tauri 2.0)
- **Keyboard automation**: [enigo](https://github.com/enigo-rs/enigo)
- **Window**: 480px wide, always-on-top
