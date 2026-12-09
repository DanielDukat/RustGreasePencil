# RustGreasePencil

A standalone native Rust **Grease Pencil v3** studio extracted from Blender's GPv3 architecture, with an integrated **Model Context Protocol (MCP)** server so LLMs can draw, animate, inspect, apply non-destructive modifiers, and visually verify artwork in real time.

## Architecture (Mapped from Blender GPv3)

| Crate | Purpose | Blender GPv3 Reference |
| --- | --- | --- |
| `crates/gp-core` | Pure-Rust GPv3 data model: `GreasePencil`, hierarchical `LayerGroup`/`Layer` tree, `BTreeMap<i32, GreasePencilFrame>` implicit-hold & explicit-end timeline frames, shared `Drawing` pool, `Stroke` (`CurvesGeometry`: Poly / Catmull-Rom / Bezier, per-point world-space `radius`, `opacity`, `vertex_color`, Newell plane normal, Earcut fill triangulation), `GpMaterial` (`MaterialGPencilStyle`), 15 non-destructive modifiers, primitives, Undo/Redo, `.gpencil.json`, `.svg`, and **Blender 4.3+ GPv3 `.py` export** | `DNA_grease_pencil_types.h`, `DNA_material_types.h`, `BKE_grease_pencil.hh`, `MOD_grease_pencil_*.cc` |
| `crates/gp-render` | Hardware-accelerated `wgpu` 3D/2D Grease Pencil renderer (WGSL screen-space extruded tapered capsule / dot / square shader with exact GPv3 hardness mask & round/flat caps + triangulated fills + 3D grid) + deterministic CPU anti-aliased PNG rasterizer for headless MCP visual feedback | `draw_grease_pencil_lib.glsl`, `draw_grease_pencil.bsl.hh` |
| `crates/gp-mcp` | MCP 2025-03-26 server with **27 Grease Pencil tools**, 3 resources, and 2 prompts over both **Streamable HTTP** (`/mcp`) and **Stdio** (`--mcp`) | — |
| `crates/gp-app` | Standalone native desktop binary (`rust-grease-pencil`) built with `eframe`/`egui` + `egui-wgpu`: interactive 3D/2D viewport, brush/eraser/primitive tools, Layers/Materials/Modifiers/Onion Skin/MCP inspector, and visual Dope Sheet timeline | `editors/grease_pencil/*` |

## Running

### 1. Native Desktop Studio + Live Streamable HTTP MCP
```bash
cargo run --release -p gp-app
```
- Opens the standalone desktop app with live GPU rendering.
- Automatically hosts the Streamable HTTP MCP server at `http://127.0.0.1:3847/mcp` (health check at `http://127.0.0.1:3847/health`).
- Every stroke, keyframe, material, modifier, or camera move made by an LLM appears **live** in the viewport.

### 2. Headless Stdio MCP Server (Claude Desktop / Antigravity / Cursor)
```bash
cargo build --release -p gp-app
```
Add to your MCP client configuration:
```json
{
  "mcpServers": {
    "rust-grease-pencil": {
      "command": "D:/DesktopDump/RustGreesePencil/target/release/rust-grease-pencil.exe",
      "args": ["--mcp"]
    }
  }
}
```

Or connect via Streamable HTTP while the desktop GUI is open:
```json
{
  "mcpServers": {
    "rust-grease-pencil-live": {
      "url": "http://127.0.0.1:3847/mcp"
    }
  }
}
```

## Viewport Controls & Shortcuts
- **Left Drag**: Draw / Erase / Place Primitive / Select
- **Middle Drag** (or **Alt + Left Drag**): Orbit 3D Camera
- **Right Drag** (or **Shift + Middle Drag**): Pan Camera
- **Scroll Wheel**: Zoom
- **`1` / `3` / `7` / `5`**: Front / Right / Top / Ortho-Persp toggle
- **`Space`**: Play / Pause animation
- **`Left` / `Right`**: Step timeline frame
- **`Ctrl+Z` / `Ctrl+Y`**: Undo / Redo
- **`Delete`**: Delete selected strokes

## Credits & Attribution

All core Grease Pencil v3 concepts, data structures (`DNA_grease_pencil_types.h`, `BKE_grease_pencil.hh`), modifiers, and GPU stroke rendering algorithms are credited to **Blender**, the **Blender Foundation**, **Joshua Leung (Aligorith)**, **Antonio Vazquez**, **Falk David**, **Lukas Tönne**, **Clément Foucault**, **Jacques Lucke**, **Hans Goudey**, **Casey Bianco-Davis**, **Yiming Wu**, **Matias Mendiola**, **Daniel Martinez Lara**, and all **Blender Authors**.

See [CREDITS.md](CREDITS.md) (or open **Credits → Blender & Grease Pencil Credits...** inside the app) for full attribution.

## License

RustGreasePencil uses the same GNU General Public License as Blender:

- As a whole, RustGreasePencil is licensed under the **GNU General Public License, Version 3 or later (`GPL-3.0-or-later`)** — see [LICENSE](LICENSE).
- Individual source files carry `SPDX-License-Identifier: GPL-2.0-or-later` (matching Blender's Grease Pencil v3 source files) — see [LICENSE-GPL-2.0](LICENSE-GPL-2.0) and [COPYING](COPYING).
- Grease Pencil v3 architecture, data structures, shaders, and modifiers are adapted from [Blender](https://www.blender.org) (copyright Blender Authors / Blender Foundation; see [blender.org/about/license](https://www.blender.org/about/license)).
