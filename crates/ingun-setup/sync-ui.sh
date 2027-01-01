#!/bin/bash
# Copies the installer screens into each app's ui folder, with the app's icon.
# Run it after changing anything in crates/ingun-setup/ui.
set -euo pipefail
cd "$(dirname "$0")/../.."
for app in kean kid kui office; do
  dest="crates/ingun-$app-app/ui/setup"
  rm -rf "$dest"
  mkdir -p "$dest"
  cp crates/ingun-setup/ui/index.html crates/ingun-setup/ui/setup.css crates/ingun-setup/ui/setup.js "$dest/"
  cp "crates/ingun-$app-app/src-tauri/icons/128x128@2x.png" "$dest/icon.png"
done
