![A diver and a whale shark beneath the surface](docs/brand/dive.jpg)

# openDive

**Control your Mac from the keyboard or by voice.** Press **⌃⌥Space**, type `open downloads` and hit Return. Finder opens, even offline. For questions and more flexible requests, choose ChatGPT through Codex, an API key or a local Ollama model.

[Build on macOS](#build-on-macos) · [Try a command](#try-a-command) · [Choose a model](#choose-a-model) · [Shortcuts](#shortcuts) · [Contribute](CONTRIBUTING.md)

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/native/review.jpg">
  <img alt="In dark mode, search for Type, edit a message, review the exact proposed text and dismiss it without typing into another app." src="docs/native/commands.gif" width="100%">
</picture>

**Try it safely.** Press **⌘/**, search for `type` and choose **Type a short message**. Edit the draft, send it and press **Esc** at the review step. Nothing gets typed into the other app.

## Build on macOS

**Source preview 0.1.0** · macOS 14+ · Tested on Apple silicon. Build locally for now. A notarized download is still pending.

Install the Xcode Command Line Tools with `xcode-select --install` and stable Rust through [rustup](https://rustup.rs/). Then build and open the app.

```sh
git clone https://github.com/obro79/openDive.git
cd openDive
bash scripts/mac-build.sh
open dist/native/openDive.app
```

The script creates a locally signed app, a ZIP for the host architecture and `SHA256SUMS` in `dist/native/`. GPUI renders with Metal. The app builds and runs without Node, Electron or a web view.

## Try a command

Search with **⌘/** by name or command, move with **↑ ↓** and press **Return** to edit. If you already have a draft, openDive keeps it in Recents and opens the example in a new thread. The microphone also writes into the draft. You decide when to send it.

| Type this | What happens |
| --- | --- |
| `open downloads` | Finder opens Downloads. |
| `open calculator` | macOS opens Calculator. |
| `next tab` | openDive sends Control-Tab to the app you came from. |
| `scroll down 400` | The original app scrolls if it owns the point under your pointer. |
| `type Thanks for the draft.` | You review the exact text before it goes to the focused field. |
| `press primary+shift+s` | You review the shortcut before openDive sends it. |

For commands that control another app, switch to that app first and summon openDive with **⌃⌥Space**. To stop a pending request or dismiss an action, press **Esc**.

[Command list](docs/native/commands.jpg) · [Action review](docs/native/review.jpg) · [Command grammar](src/actions.rs)

## Choose a model

Press **⇧⌘M** or click the model name beside the microphone. Open **Settings** with **⌘,** to edit the connection. Switching models keeps the draft in place.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/native/models.jpg">
  <img alt="In light mode, switch from local commands to ChatGPT through Codex and draft a question without sending it." src="docs/native/models.gif" width="100%">
</picture>

| Connection | Setup | Where the request goes |
| --- | --- | --- |
| On this Mac | Ready by default | The built-in command parser. No model request. |
| ChatGPT | Install Codex, run `codex login` and sign in with ChatGPT. Leave the model ID blank to use the Codex default. | The installed [Codex app server](https://developers.openai.com/codex/app-server/) using your [Codex sign-in](https://developers.openai.com/codex/auth/). |
| API key | Supply a trusted OpenAI-compatible base URL, model ID and provider-issued key. | The server's `/chat/completions` endpoint over HTTPS or loopback HTTP. |
| Ollama | Start Ollama and use an exact installed tag from `ollama list`. | The [local chat API](https://docs.ollama.com/api/chat) at `127.0.0.1:11434`. Cloud-backed models are rejected when identified by Ollama. |

A subscription works through a supported sign-in. The API connection expects an API key. Never paste browser cookies, refresh tokens or account session tokens into openDive.

[See the model picker](docs/native/models.jpg) · [See connection settings](docs/native/connections.jpg)

## What stays on your Mac

- **Commands.** The built-in parser gets the first chance on every request. An exact local command skips the provider and any screen attachment. Some direct commands run immediately. Typing, clicking and sensitive shortcuts require confirmation.
- **Actions.** Every model suggestion must parse as one supported action. Inspect it in the thread and choose **Review…** to open a separate macOS confirmation. Cancel is the default. A suggestion expires after 45 seconds or when you switch threads.
- **Threads.** Up to 32 threads stay in memory for this launch. A model request can include short excerpts from the last three model exchanges in that thread. Changing the saved connection clears this context. Your provider may retain what it receives under its own policies.
- **Credentials.** macOS preferences store the provider, model ID and endpoint. openDive keeps your API key in memory for this session. Switching away clears it. Codex handles its own credentials.
- **Screen.** Choose **+ → Share main display once** and confirm the destination before capture. The entire main display can include private windows and notifications. openDive excludes its own app and sends one image with the request. Stopping a request cannot recall data already sent.

### Optional macOS access

| Permission | When you need it |
| --- | --- |
| Accessibility | Control another app's keyboard, pointer or scroll position. |
| Microphone and Speech Recognition | Dictate into the composer. Requires on-device recognition for your language. Recording stops after 30 seconds or when you stop it. |
| Screen Recording | Attach the main display to a single request for a model that supports images. |

Manage access in **System Settings → Privacy & Security**. Check that you granted access to the copy you are running, especially after rebuilding.

## Shortcuts

| Keys | Action |
| --- | --- |
| ⌃⌥Space | Show or hide openDive while it is running |
| ⌘N · ⌘K · ⌘B | New thread · search previous threads · toggle sidebar |
| ⌘L · ⌘/ | Focus composer · search commands |
| ⇧⌘M · ⌘, | Choose a connection · edit settings |
| Return · ⇧Return | Send · insert a line break |
| ⌘Return | Review a pending action or save settings |
| Esc | Close a menu, stop, dismiss or hide |

## Develop

```sh
bash scripts/mac-check.sh
bash scripts/mac-profile.sh
```

The first command checks formatting, runs Clippy and Rust tests, builds the app and runs an isolated keyboard test from the unpacked ZIP. The second profiles three sequential smoke runs. Both need a graphical Mac session. See the [validation record](docs/validation.md) for timing, test coverage and how to record both GIFs. Follow the [release checklist](docs/launch.md) before distributing a build.

| Source | Responsibility |
| --- | --- |
| [main](src/main.rs), [view](src/view.rs), [menu](src/menu.rs) | GPUI window, keyboard input, layout and macOS menus |
| [session](src/session.rs), [assistant](src/assistant.rs) | Thread context, connection validation and proposal review |
| [models](src/models.rs) | Codex, Chat Completions and Ollama transports |
| [actions](src/actions.rs), [mac](src/mac.rs) | Command grammar, target checks, input events and global shortcut |
| [capture](src/capture.rs), [dictation](src/dictation.rs) | ScreenCaptureKit, AVAudioEngine and Speech bindings |
| [smoke](src/smoke.rs) | Packaged-window checks using synthetic data |

Read the [contribution guide](CONTRIBUTING.md), [code of conduct](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md) before submitting changes.

## Credits and license

openDive began with [Opensky](https://github.com/saadkamal/opensky) by Saad Kamal and contributors. The native Mac version is a Rust rewrite. This preview focuses on discrete commands and one-shot screen input. Continuous live sessions and Windows and Linux builds are outside this release.

Released under the [MIT license](LICENSE). The original copyright notice is retained. See [third-party notices](THIRD_PARTY.md) for icon credits and dependency licenses.
