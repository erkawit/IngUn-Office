window.INGUN_RELEASE = {
  suite: 'IngUn Office',
  version: '0.1.0',
  releasedAt: '2026-12-31',
  repoUrl: 'https://github.com/erkawit/IngUn-Office',
  releasesUrl: 'https://github.com/erkawit/IngUn-Office/releases',
  orstUrl: 'https://dictionary.orst.go.th/',
  trialActive: true,
  singleAppThb: 459,
  bundleAllThreeThb: 1090,
  savingsThb: 287,
  apiBase: '',
  // Files attached to the latest GitHub release. The names stay the same
  // from version to version, so these links always give the newest build.
  downloadBase: 'https://github.com/erkawit/IngUn-Office/releases/latest/download/',
  files: {
    windows: { kind: 'ตัวติดตั้ง .exe', name: (a) => `IngUn-${cap(a)}-Windows-x64-Setup.exe` },
    mac: { kind: 'ตัวติดตั้ง .dmg', name: (a) => `IngUn-${cap(a)}-macOS-universal.dmg`, alt: { label: '.zip', name: (a) => `IngUn-${cap(a)}-macOS-universal.zip` } },
    linux: { kind: 'AppImage', name: (a) => `IngUn-${cap(a)}-Linux-x86_64.AppImage`, alt: { label: '.deb', name: (a) => `IngUn-${cap(a)}-Linux-amd64.deb` } },
    android: { kind: 'APK (arm64)', name: (a) => `IngUn-${cap(a)}-Android-arm64.apk` }
  }
};
function cap(a) { return a.charAt(0).toUpperCase() + a.slice(1); }
