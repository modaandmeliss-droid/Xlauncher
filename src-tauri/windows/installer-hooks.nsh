; XLauncher NSIS update behavior.
; When an existing per-user installation is detected, restart this setup in
; Tauri update mode. /UPDATE tells the previous uninstaller to preserve app
; data and shortcuts; /P skips the maintenance pages; /R starts XLauncher
; after the update. Fresh installs continue through the normal wizard.

!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define MUI_CUSTOMFUNCTION_GUIINIT XLauncherAutoUpdate

Function XLauncherAutoUpdate
  ; Do not relaunch if this is already the update-mode instance.
  ${GetParameters} $R9
  ${GetOptions} $R9 "/UPDATE" $R8
  ${IfNot} ${Errors}
    Return
  ${EndIf}

  ${GetOptions} $R9 "/P" $R8
  ${IfNot} ${Errors}
    Return
  ${EndIf}

  ; The default Tauri NSIS install mode is currentUser.
  ReadRegStr $R0 HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\XLauncher" "UninstallString"
  ${If} $R0 != ""
    Exec '"$EXEPATH" /P /UPDATE /R'
    Quit
  ${EndIf}
FunctionEnd
