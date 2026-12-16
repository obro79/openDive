# Deep dive in Excalidraw

[Download the editable portrait](https://github.com/obro79/openDive/raw/refs/heads/main/examples/deep-dive.excalidraw) and open it in [Excalidraw](https://excalidraw.com/) with **Open**. Try moving the little fish, changing a stripe or recoloring the helmet. The file contains 333 closed paths. There’s no embedded bitmap.

## Make the scene locally

From the project root on a Mac with the [build tools](../README.md#build-for-mac) installed, run

```sh
cargo run --locked --release --example plot < examples/deep-dive.plot > portrait.excalidraw
```

The [example](plot.rs) sends each of the 5,807 coordinate pairs through [openDive’s command parser](../src/actions.rs) as a single `click x y` command. It takes the validated points and writes an editable [Excalidraw scene](https://docs.excalidraw.com/docs/codebase/json-schema) to standard output. This offline example never dispatches clicks, controls a browser or calls a model. The Mac app still reviews desktop clicks individually.

## Draw your own

Each line of [deep-dive.plot](deep-dive.plot) gives one shape in drawing order. Start with the stroke color, fill color and stroke width. Follow them with space-separated `x,y` pairs in the range 0–1000. The origin is the upper left. A filled shape ends where it started.

```text
// A gold pennant on a navy pole
#102942 #ffa935 4 220,150 790,330 220,510 220,150
#102942 - 8 220,150 220,850
```

Use six-digit hex colors, or `-` for transparent. Stroke widths range from 1 to 20. A transparent stroke can have width 0. Run `cargo test --locked --release --example plot` to check the parser and regenerate the sample scene in memory.

## How the GIF was made

The original diving cat illustration was generated with ImageGen, traced into six colors and simplified into polygons. We loaded the Rust example’s output with `@excalidraw/excalidraw` 0.18.1 and exported its SVG. The [replay](../docs/native/deep-dive.gif) reveals those shapes in order, with a moving point and a sample of the parsed coordinates. The replay panel is a visualization for the README. The [still image](../docs/native/deep-dive.png) shows the finished drawing.
