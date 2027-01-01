; The setup program shows IngUn's own installer screens: see
; installer/windows/ingun-setup.nsh. This is the app it unpacks to show them.
!define INGUN_SETUP_EXE "${__FILEDIR__}\..\..\..\..\target\release\ingun-office.exe"
!include "${__FILEDIR__}\..\..\..\..\installer\windows\ingun-setup.nsh"
