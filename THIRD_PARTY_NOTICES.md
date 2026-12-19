# Third-party notices

ProtoArt Fold is built with these open-source libraries (Rust crates, compiled into the app). Each keeps its own
licence; the full list of every crate and version is in `src-tauri/Cargo.lock`.

| Library | Use | Licence |
| --- | --- | --- |
| [Tauri](https://tauri.app) and tauri-plugin-dialog | App window, file dialogs | MIT or Apache-2.0 |
| [image](https://github.com/image-rs/image) | Reading pictures | MIT or Apache-2.0 |
| [tiny-skia](https://github.com/RazrFalcon/tiny-skia) | Drawing the folder and app icons | BSD-3-Clause |
| [objc2](https://github.com/madsmtm/objc2), objc2-app-kit, objc2-foundation | Calling macOS (NSWorkspace, NSImage) | MIT |
| [ureq](https://github.com/algesten/ureq) | Update checks and downloads | MIT or Apache-2.0 |
| [ed25519-dalek](https://github.com/dalek-cryptography/curve25519-dalek) | Checking update signatures | BSD-3-Clause |
| [sha2](https://github.com/RustCrypto/hashes) | Checking update checksums | MIT or Apache-2.0 |
| [serde](https://serde.rs), serde_json, base64 | Settings and data | MIT or Apache-2.0 |

The build tool `@tauri-apps/cli` (MIT or Apache-2.0) is used only to build the app and is not included in it.
