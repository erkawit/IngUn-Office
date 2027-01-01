# Installers

How the IngUn apps install, modelled on IngUn Explorer's installer.

- **Windows**: Tauri's NSIS setup program, with
  `windows/ingun-setup.nsh` added through each app's
  `src-tauri/windows/hooks.nsh`. Double-clicked, it unpacks the app and starts
  it with `--setup`: the app shows its own installer screens
  (`crates/ingun-setup`) and runs the setup program again with `/S`. With
  `/CLASSIC`, or when the screens can't start, the setup program's own pages
  show, in Thai (`windows/Thai.nsh`) with each app's pictures.
- **macOS**: a disk image with a background per app (`mac/dmg-<app>.png` and
  `@2x`, drawn from `mac/dmg-background.html`; the build joins them into a
  `.tiff`). Double-clicking the app on the disk image opens the same installer
  screens, which copy it to Applications. Dragging it there works too.
- **Linux**: `.deb`, `.rpm` and `.AppImage`, with a Thai menu entry
  (`src-tauri/linux/app.desktop`) and software-center details
  (`src-tauri/linux/metainfo.xml`).

The installer screens live in `crates/ingun-setup/ui`; run
`crates/ingun-setup/sync-ui.sh` after changing them. To look at them without
installing, start an app with `--setup-preview` (or `--setup-preview=fail`),
or open `crates/ingun-<app>-app/ui/setup/index.html?app=<app>&lang=th` in a
browser. `make-images.py` redraws the Windows pictures.
