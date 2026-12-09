# Credits & Attribution

**RustGreasePencil** is a standalone Rust port and adaptation of **Blender's Grease Pencil v3** architecture. All core Grease Pencil concepts, data structures, timeline semantics, modifiers, and GPU stroke rendering techniques originate from **Blender** and the extraordinary community of developers and artists behind it.

## Blender & Blender Foundation

- **Blender** — https://www.blender.org
- **Blender Foundation & Blender Institute** — Founded by **Ton Roosendaal**
- **All Blender Authors & Contributors** — https://projects.blender.org/blender/blender/src/branch/main/AUTHORS

## Blender Grease Pencil Creators & Module Developers

Special credit and gratitude to the creators, architects, and maintainers of Blender Grease Pencil (v1, v2, and v3):

- **Joshua Leung (Aligorith)** — Original creator of Blender Grease Pencil
- **Antonio Vazquez** — Lead Grease Pencil developer (GPv2 & GPv3)
- **Falk David** — Grease Pencil v3 Module Lead & core architecture
- **Lukas Tönne** — Grease Pencil v3 core, modifiers & geometry systems
- **Clément Foucault** — Draw Manager, EEVEE & Grease Pencil GPU stroke shaders (`draw_grease_pencil_lib.glsl`, `draw_grease_pencil.bsl.hh`)
- **Jacques Lucke** & **Hans Goudey** — `CurvesGeometry` & attribute systems powering Grease Pencil v3
- **Casey Bianco-Davis** — Grease Pencil v3 tools & development
- **Yiming Wu** — Grease Pencil Line Art & rendering features
- **Matias Mendiola** & **Daniel Martinez Lara** — Grease Pencil design, brush workflows & artistic direction
- **Pratik Borhade**, **Sietse Brouwer**, **Campbell Barton**, and the entire **Blender Grease Pencil Module & community**

## Upstream Open-Source Projects

RustGreasePencil is built on top of the open-source Rust and graphics ecosystem:

- **wgpu** — Cross-platform WebGPU/Vulkan/DX12/Metal graphics API in Rust
- **egui / eframe / egui-wgpu** — Immediate-mode GUI framework
- **glam** — Fast SIMD linear algebra library
- **earcutr** — Polygon fill triangulation
- **tokio** & **axum** — Async runtime & HTTP server for Streamable HTTP MCP
- **serde** / **serde_json**, **clap**, **png**, **gif**, **rfd**, **tracing**
- **Model Context Protocol (MCP)** — JSON-RPC 2.0 protocol specification (2025-03-26)

## License

In accordance with Blender's licensing, **RustGreasePencil** is free and open-source software licensed under the **GNU General Public License**:

- Combined program: **GNU GPL v3.0 or later (`GPL-3.0-or-later`)** — see [LICENSE](LICENSE)
- Individual source files: **GNU GPL v2.0 or later (`GPL-2.0-or-later`)** — see [LICENSE-GPL-2.0](LICENSE-GPL-2.0) and [COPYING](COPYING)
