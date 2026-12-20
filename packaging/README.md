# Packaging

Moonglow Viewer ships as an AppImage and a Flatpak for Linux, an installer
for Windows, and a universal app in a disk image for macOS. Each package
holds both programs: `moonglow-viewer` (the window) and `mgv` (the command
line), with the license, the third-party license notices
(`third_party_licenses.py`) and the user manual.

| Package | Script | Where it runs | Output (`target/dist/`) |
| --- | --- | --- | --- |
| AppImage | `linux/build-appimage.sh` | Linux, with `appimagetool` | `MoonglowViewer-<version>-<arch>.AppImage` |
| Flatpak | `flatpak/build-flatpak.sh` | Linux, with `flatpak-builder` | `MoonglowViewer-<version>-<arch>.flatpak` |
| Windows installer | `windows/build-installer.ps1` | Windows, with Inno Setup 6 | `MoonglowViewer-<version>-windows-x64-setup.exe` |
| macOS app | `macos/build-app.sh` | macOS, both Rust targets | `MoonglowViewer-<version>-macos.dmg` |

All build with the `dist` profile (thin LTO, symbols kept for crash
reports). The version is the workspace's in `Cargo.toml`.

The release workflow (`.github/workflows/release.yml`) builds the AppImage,
the installer and the disk image on a `v*` tag and drafts a release with
them. The Flatpak is built locally.

## The Moonglow Toolset crates

The viewer's toolset crates come from github.com/jadzziaa/moonglow-toolset,
at a release tag (`Cargo.toml`; the commit in `Cargo.lock`). The Flatpak
build vendors every crate first (`cargo vendor`), then builds offline in
the sandbox.

## Direct3D 12 on Windows

The installer puts Microsoft's DirectX Shader Compiler (`dxcompiler.dll`)
beside both programs. Direct3D 12 uses it to compile game shaders, including
normal-mapped materials that the older FXC compiler cannot handle.

The Windows build runs `windows/dxc.ps1`. It downloads the same
[DXC release](https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.9.2609)
as Toolset 5.33.0, checks the archive's SHA-256 and takes the x64
`dxcompiler.dll` only. The installer omits `dxil.dll`. The script combines
the archive's LLVM and MIT licenses with the matching third-party notices
from `windows/dxc/`. The package lists all three in
`THIRD-PARTY-LICENSES.txt`.

When upgrading DXC, update the tag, archive name, digest, notices and link
together. Run `python3 -m unittest discover -s packaging` to check the
notice reader.

## Names

The app ID `io.github.moonglow_toolset.MoonglowViewer` (macOS:
`io.github.moonglow-toolset.MoonglowViewer`, bundle IDs take no
underscores) names the desktop entry, the icon, the AppStream component and
the window (`APP_ID` in `apps/moonglow-viewer/src/main.rs`); change them
together. `.mdl` files are offered as `model/x-nwn-mdl` (Linux), an
optional association (Windows) and a document type (macOS); other programs
use `.mdl` too, so none of them claims the extension by default.

## The icon

`icons/moonglow-viewer.svg` is the source; `icons/render.sh` renders the
PNGs, the `.ico` and the `.icns` (rsvg-convert and Pillow), which are
committed.

## Signing

The Windows installer is unsigned and the macOS app is signed ad hoc. To
sign the macOS app with a Developer ID, set `CODESIGN_IDENTITY`, then
notarize the disk image (`xcrun notarytool submit --wait`, `xcrun stapler
staple`).
