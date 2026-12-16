# Getting started on Mac

After [building openDive](../README.md#build-for-mac), open `dist/native/openDive.app`. With **On this Mac** selected, type `open downloads` and press **Return**. Finder should open Downloads. This works offline without an account or Accessibility access.

While openDive is running, press **Control–Option–Space** (⌃⌥Space) to show or hide it. If the footer says **Shortcut unavailable**, quit any second copy, check for another app using those keys and reopen openDive.

## Try action review without typing into another app

1. Focus a blank TextEdit document and summon openDive with **⌃⌥Space**.
2. Press **⌘/**, search for `type`, select **Type a short message** with the arrow keys and press **Return**. Edit the draft to `type Hello from openDive`.
3. Press **Return** to see the proposed text. Press **Esc** to dismiss it. The document should stay blank.

To proceed with a proposal, press **⌘Return** and check the target and action in the macOS dialog before choosing **Allow once**. Proposals expire after 45 seconds or when you switch threads. Every model action needs review. Some direct commands, including opening Downloads, run immediately.

## Connect a model

Press **⇧⌘M** to choose a connection or **⌘,** to [edit settings](native/connections.jpg). Use **Tab** between fields and **⌘Return** to save. Test with a question like `What is the capital of Japan?` Exact commands such as `open downloads` bypass the model even when one is selected.

### ChatGPT through Codex

Install Codex and [sign in with ChatGPT](https://developers.openai.com/codex/auth/). If you use the CLI, run `codex login` in Terminal. Choose **ChatGPT** and leave **Model ID** blank for the Codex default.

If Terminal finds Codex but openDive cannot, compare `command -v codex` with the paths below. openDive starts the first file it finds in this order, independently of your shell’s `PATH`.

```text
/opt/homebrew/bin/codex
/usr/local/bin/codex
/Applications/Codex.app/Contents/Resources/codex
~/.local/bin/codex
~/.codex/packages/standalone/current/bin/codex
```

Check that the first match is the installation you signed into, then reopen openDive.

### API key

Enter a trusted OpenAI-compatible **Base URL** such as `https://api.openai.com/v1`, an exact **Model ID** and a key issued by that provider. openDive appends `/chat/completions` if missing. Use HTTPS or loopback HTTP. Remove credentials, query parameters and fragments from the URL.

Only the provider, model ID and endpoint go into preferences. The key stays in memory until you quit or switch providers. Changing the endpoint requires a fresh key entry. Never paste browser cookies or session tokens.

### Ollama

Start [Ollama](https://docs.ollama.com/api/chat) on this Mac and copy the full installed model tag from `ollama list` into **Ollama model**. If it fails, check that Ollama is listening at `127.0.0.1:11434`. openDive rejects models that Ollama identifies as remote. For screen questions, choose a local model with vision support.

## Fix permission errors

In **System Settings → Privacy & Security**, check the copy of openDive you are running, especially after rebuilding. Grant only the access you need and reopen the app if macOS asks.

| Symptom | What to check |
| --- | --- |
| Can’t verify the original app | Enable **Accessibility**, focus the intended field and summon openDive again with **⌃⌥Space**. For scrolling, keep the pointer over that app. |
| Dictation won’t start | Check **Speech Recognition** and **Microphone**. Your language must support on-device recognition. Dictation fills the draft for you to edit before sending. |
| Screen capture unavailable | Check **Screen Recording** and select an image-capable model. Choose **+ → Share main display once** again for a fresh request. |

Before confirming **Share once**, check the destination and hide private windows and notifications. The image covers the entire main display except openDive’s own windows. Exact local commands skip capture. **Esc** can stop a request but cannot recall data already sent.

Threads last until you quit. A model can receive excerpts from up to three previous exchanges in the current thread. Press **⌘N** for a fresh thread or **⌘K** to search recents. Providers may retain what they receive.
