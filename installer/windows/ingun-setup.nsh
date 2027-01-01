; The IngUn installer screens, for the setup program Tauri makes on Windows.
; Each app's src-tauri/windows/hooks.nsh defines INGUN_SETUP_EXE and includes
; this file (tauri.conf.json > bundle > windows > nsis > installerHooks).
;
; Double-clicked, the setup program unpacks the app to a temporary folder and
; starts it with --setup. The app shows the installer screens (crates/ingun-setup)
; and runs this program again with /S for the actual work, as IngUn Explorer's
; installer does. If the screens can't start, and with /P, /UPDATE or /CLASSIC,
; the setup program shows its own pages instead.

; The app goes in the setup program twice. A larger dictionary lets the second
; copy take almost no room.
SetCompressorDictSize 64

!define MUI_CUSTOMFUNCTION_GUIINIT IngUnOwnScreens

Function IngUnOwnScreens
  Push $0
  Push $1
  Push $2
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/P" $1
  IfErrors 0 classic
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  IfErrors 0 classic
  ClearErrors
  ${GetOptions} $0 "/CLASSIC" $1
  IfErrors 0 classic

  InitPluginsDir
  ; Under another name, so that the setup program's check for a running copy
  ; of the app does not find the screens.
  File "/oname=$PLUGINSDIR\ingun-setup.exe" "${INGUN_SETUP_EXE}"
  StrCpy $2 0
  IfFileExists "$INSTDIR\uninstall.exe" 0 +2
    StrCpy $2 1
  ClearErrors
  ExecWait '"$PLUGINSDIR\ingun-setup.exe" --setup "--exe=$EXEPATH" "--dir=$INSTDIR" --old=$2' $1
  IfErrors classic
  StrCmp $1 0 0 classic
  ; Installed, or closed by the person: either way this program is done.
  Pop $2
  Pop $1
  Pop $0
  Quit

  classic:
  Pop $2
  Pop $1
  Pop $0
FunctionEnd
