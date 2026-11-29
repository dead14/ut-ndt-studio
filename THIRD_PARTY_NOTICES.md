# Third-Party Notices

UTX 2.1.0 Stable is distributed with third-party Rust software. Those components remain subject to their own licenses; the UTX custom license does not replace them.

Direct runtime dependencies:

| Component | Purpose | Upstream license |
| --- | --- | --- |
| `eframe` / `egui` | Desktop UI and rendering | MIT OR Apache-2.0 |
| `image` | PNG/BMP decoding and screenshots | MIT OR Apache-2.0 |
| `serde` / `serde_json` | Session serialization | MIT OR Apache-2.0 |
| `rfd` | Native file dialogs | MIT |

The complete resolved dependency graph and versions are recorded in `Cargo.lock`. Copyright and full license texts for transitive dependencies are available from their upstream packages in the Cargo registry.

UTX itself is licensed separately under `LicenseRef-UTStudio-NC-SA`; see `LICENSE` and `NOTICE`.
