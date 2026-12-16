//! Offline Excalidraw export. No actions are dispatched.
//! cargo run --example plot < drawing.txt > drawing.excalidraw
//! Each line gives stroke, fill, width and normalized points. Use - for transparent.
//! #111111 - 2 0,500 1000,500
//! - #ffcc00 0 50,50 100,50 100,100 50,50

use opendive::actions::{parse, Action, MouseButton};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn color(token: Option<&str>) -> Result<&str, &'static str> {
    match token {
        Some("-") => Ok("transparent"),
        Some(hex)
            if hex.len() == 7
                && hex.starts_with('#')
                && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            Ok(hex)
        }
        _ => Err("expected #rrggbb or -"),
    }
}

fn point(pair: &str) -> Result<[i32; 2], &'static str> {
    let (x, y) = pair.split_once(',').ok_or("expected x,y")?;
    // The spoken command parser also accepts punctuation. Keep the file grammar strict.
    if !x.bytes().chain(y.bytes()).all(|b| b.is_ascii_digit()) {
        return Err("expected decimal x,y");
    }
    match parse(&format!("click {x} {y}")) {
        Some(Action::Click {
            x,
            y,
            button: MouseButton::Left,
            count: 1,
        }) => Ok([x.into(), y.into()]),
        _ => Err("expected click coordinates in 0..1000"),
    }
}

fn stroke(line: &str, id: usize) -> Result<Value, &'static str> {
    let mut fields = line.split_whitespace();
    let ink = color(fields.next())?;
    let fill = color(fields.next())?;
    let width = fields
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .ok_or("expected integer width")?;
    if width > 20 || (width == 0 && ink != "transparent") {
        return Err("expected width 1..20 or 0 for transparent strokes");
    }
    let mut points = fields.map(point).collect::<Result<Vec<_>, _>>()?;
    if points.len() < 2 {
        return Err("expected at least two points");
    }
    if fill != "transparent" && (points.len() < 4 || points.first() != points.last()) {
        return Err("a filled path must have three vertices and close on the first point");
    }
    if fill == "transparent" && ink == "transparent" {
        return Err("expected a visible stroke or fill");
    }
    let [x, y] = points[0];
    let (mut left, mut top, mut right, mut bottom) = (x, y, x, y);
    for [px, py] in &mut points {
        left = left.min(*px);
        right = right.max(*px);
        top = top.min(*py);
        bottom = bottom.max(*py);
        *px -= x;
        *py -= y;
    }
    Ok(json!({
        "type": "line", "id": format!("plot-{id}"), "seed": id, "version": 1,
        "versionNonce": id, "updated": 1, "isDeleted": false, "locked": false,
        "x": x, "y": y, "width": right-left, "height": bottom-top, "angle": 0,
        "points": points, "strokeColor": ink, "backgroundColor": fill,
        "strokeWidth": width, "strokeStyle": "solid", "fillStyle": "solid",
        "roughness": 0, "roundness": null, "opacity": 100, "groupIds": [],
        "frameId": null, "boundElements": null, "link": null,
        "startBinding": null, "endBinding": null, "startArrowhead": null, "endArrowhead": null
    }))
}

fn scene(input: impl BufRead) -> io::Result<Value> {
    let mut elements = Vec::new();
    for (index, line) in input.lines().enumerate() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        elements.push(stroke(line, elements.len() + 1).map_err(|reason| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: {reason}", index + 1),
            )
        })?);
    }
    Ok(json!({
        "type": "excalidraw", "version": 2, "source": env!("CARGO_PKG_REPOSITORY"),
        "elements": elements, "appState": {"viewBackgroundColor": "#ffffff"}, "files": {}
    }))
}

fn main() -> io::Result<()> {
    let drawing = scene(io::stdin().lock())?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut out, &drawing)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_closed_paths_and_signed_offsets() {
        let input =
            b" // ignore\n\n- #ffee00 0 900,100 0,1000 1000,0 900,100\n#FFFFFF - 20 0,0 0,1000";
        let drawing = scene(&input[..]).unwrap();
        let lines = drawing["elements"].as_array().unwrap();
        assert_eq!(lines.len(), 2);
        let first = &lines[0];
        assert_eq!(first["id"], "plot-1");
        assert_eq!(first["strokeWidth"], 0);
        assert_eq!(first["strokeColor"], "transparent");
        assert_eq!(first["width"], 1000);
        assert_eq!(first["height"], 1000);
        assert_eq!(
            first["points"],
            json!([[0, 0], [-900, 900], [100, -100], [0, 0]])
        );
        assert_eq!(lines[1]["strokeWidth"], 20);
        assert_eq!(lines[1]["width"], 0);
    }

    #[test]
    fn reproduces_the_readme_portrait() {
        let drawing = scene(&include_bytes!("deep-dive.plot")[..]).unwrap();
        let expected: Value =
            serde_json::from_slice(include_bytes!("deep-dive.excalidraw")).unwrap();
        assert_eq!(drawing, expected);
        let paths = drawing["elements"].as_array().unwrap();
        assert_eq!(paths.len(), 333);
        let count: usize = paths
            .iter()
            .map(|path| path["points"].as_array().unwrap().len())
            .sum();
        assert_eq!(count, 5807);
        assert!(drawing["files"].as_object().unwrap().is_empty());
    }

    #[test]
    fn rejects_invalid_strokes_with_line_number() {
        for bad in [
            "#ab12xy - 1 1,1 2,2",
            "#123456 - 0 1,1 2,2",
            "- #ffffff 21 1,1 2,2",
            "- - 0 1,1 2,2",
            "- #ffffff 0 1,1 2,2 3,1",
            "- #ffffff 0 1,1 2,2 1,1",
            "#123456 - 1 1,1",
            "#123456 - 1 1001,0 0,1",
            "#123456 - 1 0,-1 0,1",
            "#123456 - 1 1,,2 3,4",
            "#123456 - 1 1,2 3,4.",
        ] {
            let input = format!("// comment\n{bad}");
            let error = scene(input.as_bytes()).unwrap_err();
            assert!(error.to_string().starts_with("line 2:"), "{bad}");
        }
    }
}
