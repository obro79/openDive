# ![openDive](docs/brand/openDive.jpg)

**A keyboard and voice assistant for macOS, written in Rust.** Press **⌃⌥Space** from any app. Open Downloads, switch tabs or dictate a message. Built-in commands work offline without an account.

[![Download openDive for Mac (.dmg)](docs/brand/download-mac.svg)](https://github.com/obro79/openDive/releases/download/v0.1.0/openDive-0.1.0-mac-arm64.dmg)

**Apple silicon · macOS 14+ · v0.1.0 preview** · [Release notes and SHA-256](https://github.com/obro79/openDive/releases/tag/v0.1.0)

Open the DMG, drag **openDive** to **Applications**, then launch it from there. **Expect a first-open warning.** This preview has an ad hoc signature and no Apple notarization. Gatekeeper blocked it in testing. [First-open help](docs/getting-started.md#install-the-mac-preview)

[Build from source](#build-for-mac) · [Connect a model](#connect-a-model) · [Keyboard shortcuts](docs/native/shortcuts.jpg) · [Contribute](CONTRIBUTING.md)

## 5,807 points. One diving cat.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/native/deep-dive.png">
  <img src="docs/native/deep-dive.gif" width="100%" alt="An offline replay of openDive parsing coordinates as a tabby cat in a brass diving helmet takes shape in Excalidraw.">
</picture>

[Download the editable drawing](https://github.com/obro79/openDive/raw/refs/heads/main/examples/deep-dive.excalidraw) · [Run the Rust example](examples/README.md)

This offline example turns openDive’s parsed coordinates into 333 editable Excalidraw shapes. The GIF replays the exported artwork. No desktop clicks are sent.

## Build for Mac

To compile openDive yourself, install the Xcode Command Line Tools (`xcode-select --install`) and [stable Rust](https://rustup.rs/). Then run the following in Terminal.

```sh
git clone https://github.com/obro79/openDive.git
cd openDive
bash scripts/mac-build.sh
open dist/native/openDive.app
```

The script builds and signs a local copy. The app uses GPUI, Metal and objc2, with no Electron, browser runtime or Node dependency.

## Try it in a minute

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/native/review.jpg">
  <img src="docs/native/commands.gif" width="100%" alt="Search for the Type command, edit a message, check the proposed text and destination, then dismiss the action.">
</picture>

*The command picker and action review in the Mac app. This demo uses sample text and a simulated TextEdit destination.*

With **On this Mac** selected, press **⌘1** and then **Return**. Finder opens Downloads. Press **⌃⌥Space** to bring openDive back.

| Try this | What to expect |
| --- | --- |
| **⌘N** then **⌘2** | Edit a sample message. Press Return to preview the action, then Esc to dismiss it. |
| **⌘/** then `tab` | Search by name or command. Use the arrow keys and Return to insert a draft. |
| `next tab` | Switch tabs in the app you came from. Requires Accessibility. |
| **⌘K** | Find earlier threads and unfinished drafts from this session. |
| **⇧⌘/** | Open the [keyboard guide](docs/native/shortcuts.jpg). |

**Runs locally** means Return runs the command on your Mac. **Review first** means you can inspect the action before it runs. Typing, clicks, sensitive shortcuts and every model proposal require a second confirmation in macOS. Cancel is the default. Proposals expire after 45 seconds or when you switch threads.

## Connect a model

Press **⇧⌘M** to switch connections without losing your draft. Exact built-in commands still run locally.

| Connection | What you need |
| --- | --- |
| ChatGPT through Codex | Install Codex and sign in with ChatGPT. Leave the model ID blank to use the Codex default. |
| API key | A trusted OpenAI-compatible Chat Completions endpoint, model ID and provider-issued key. |
| Ollama | Start Ollama on your Mac and choose a local model tag from `ollama list`. |

[Setup and troubleshooting](docs/getting-started.md) · [Connection settings](docs/native/connections.jpg)

<details>
<summary>Watch the model picker in light mode</summary>

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/native/models.jpg">
  <img src="docs/native/models.gif" width="100%" alt="Choose ChatGPT through Codex and draft a question without sending it.">
</picture>

</details>

## What leaves your Mac?

- **Dictation** runs on device and fills the draft. Recording stops after 30 seconds or when you stop it.
- **Model requests** send your prompt and may include excerpts from the last three model exchanges in the thread. Changing the saved connection clears that context. Provider retention policies apply.
- **Screen sharing** sends one image of the main display after you confirm the destination. Other windows and notifications can appear. Exact local commands skip capture.
- **Threads and API keys** stay in memory for this session. Switching away clears the key. Preferences store the connection type, model ID and endpoint. Codex manages its own sign-in.

See [Mac permissions](docs/getting-started.md#fix-permission-errors) and the [security policy](SECURITY.md).

## Help shape openDive

Which Mac task would you like to do in one command? [Suggest one](https://github.com/obro79/openDive/issues/new?template=feature.yml) with an example and the result you expect. If openDive is useful to you, a GitHub star helps others find it.

For code changes, start with the [contribution guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md). Run `bash scripts/mac-check.sh` to test the packaged app. See the [validation record](docs/validation.md) for measurements and instructions to reproduce both demos.

[![Mac build and tests](https://github.com/obro79/openDive/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/obro79/openDive/actions/workflows/ci.yml)

## Credits

openDive began with [Opensky](https://github.com/saadkamal/opensky) by Saad Kamal and contributors. This native Rust rewrite targets macOS. The [MIT license](LICENSE) retains the original copyright notice. See [third-party notices](THIRD_PARTY.md) for icon and dependency credits.
