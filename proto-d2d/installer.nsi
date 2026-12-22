; Installer for the native app, built by package.ps1:
;   makensis /DVERSION=x.y.z /DEXE=<exe> /DOUTFILE=<setup.exe> installer.nsi
; It takes over the Tauri install: same folder, same uninstall entry. The v0.5.0 updater
; runs it as `/P /UPDATE /R`. Data in %APPDATA%\SeeTaskReminder is never touched.
Unicode true
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "MUI2.nsh"

; PRODUCT keys the install folder and the registry, so it keeps the old name; DISPLAY is what
; the user reads.
!define PRODUCT "See Task Reminder"
!define DISPLAY "See"
!define PUBLISHER "See? That's me"
!define MAIN "See.exe"
; the native exe up to v0.6.2: stopped and removed on update
!define OLD_MAIN "SeeTaskReminder.exe"
!define TAURI_MAIN "see-task-reminder.exe"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"
!define DIRKEY "Software\${PUBLISHER}\${PRODUCT}"

Name "${DISPLAY}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
InstallDir "$LOCALAPPDATA\${PRODUCT}"
InstallDirRegKey HKCU "${DIRKEY}" ""
!define MUI_ICON "see.ico"
!define MUI_UNICON "see.ico"

Var Passive
Var Restart

!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!define MUI_FINISHPAGE_RUN "$INSTDIR\${MAIN}"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1057 "ProductName" "${DISPLAY}"
VIAddVersionKey /LANG=1057 "FileDescription" "${DISPLAY}"
VIAddVersionKey /LANG=1057 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1057 "LegalCopyright" "${PUBLISHER}"

Function .onInit
  ${GetParameters} $0
  StrCpy $Passive 0
  StrCpy $Restart 0
  ClearErrors
  ${GetOptions} $0 "/P" $1
  ${IfNot} ${Errors}
    StrCpy $Passive 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/R" $1
  ${IfNot} ${Errors}
    StrCpy $Restart 1
  ${EndIf}
FunctionEnd

Function SkipIfPassive
  ${If} $Passive = 1
    Abort
  ${EndIf}
FunctionEnd

Function .onInstSuccess
  ${If} $Restart = 1
    Exec '"$INSTDIR\${MAIN}"'
  ${EndIf}
FunctionEnd

; The app that started us is finishing its queued writes: give it 15 s before killing it.
!macro StopApps un
Function ${un}StopApps
  StrCpy $1 0
  ; wait on whichever native exe is installed
  StrCpy $2 "$INSTDIR\${MAIN}"
  ${IfNot} ${FileExists} "$2"
    StrCpy $2 "$INSTDIR\${OLD_MAIN}"
  ${EndIf}
  ${Do}
    ${IfNot} ${FileExists} "$2"
      ${ExitDo}
    ${EndIf}
    ; a running exe cannot be opened for writing
    ClearErrors
    FileOpen $0 "$2" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    Sleep 500
    IntOp $1 $1 + 1
  ${LoopUntil} $1 >= 30
  nsExec::Exec 'taskkill /F /IM "${MAIN}"'
  Pop $0
  nsExec::Exec 'taskkill /F /IM "${OLD_MAIN}"'
  Pop $0
  nsExec::Exec 'taskkill /F /IM "${TAURI_MAIN}"'
  Pop $0
  ; development builds of the native app hold the same single-instance lock
  nsExec::Exec 'taskkill /F /IM "proto-d2d.exe"'
  Pop $0
  Sleep 500
FunctionEnd
!macroend
!insertmacro StopApps ""
!insertmacro StopApps "un."

Section
  ${If} $Passive = 1
    SetAutoClose true
  ${EndIf}
  Call StopApps
  SetOutPath "$INSTDIR"
  File "/oname=${MAIN}" "${EXE}"
  File "/oname=icon.ico" "see.ico"
  Delete "$INSTDIR\${TAURI_MAIN}"
  Delete "$INSTDIR\${OLD_MAIN}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; moves the old app's autostart to the new exe, so it does not start twice
  ExecWait '"$INSTDIR\${MAIN}" --migrate-autostart'

  ; shortcuts carry the display name; the ones under the old name are replaced, not doubled
  CreateShortcut "$SMPROGRAMS\${DISPLAY}.lnk" "$INSTDIR\${MAIN}" "" "$INSTDIR\icon.ico"
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  ${If} ${FileExists} "$DESKTOP\${PRODUCT}.lnk"
  ${OrIf} ${FileExists} "$DESKTOP\${DISPLAY}.lnk"
    CreateShortcut "$DESKTOP\${DISPLAY}.lnk" "$INSTDIR\${MAIN}" "" "$INSTDIR\icon.ico"
    Delete "$DESKTOP\${PRODUCT}.lnk"
  ${EndIf}
  ; same icon path as before: tell Explorer to drop the cached picture
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  WriteRegStr HKCU "${DIRKEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${DISPLAY}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  DeleteRegValue HKCU "${UNINSTKEY}" "MainBinaryName"
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
SectionEnd

Section Uninstall
  Call un.StopApps
  ExecWait '"$INSTDIR\${MAIN}" --remove-autostart'
  Delete "$INSTDIR\${MAIN}"
  Delete "$INSTDIR\${OLD_MAIN}"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${DISPLAY}.lnk"
  Delete "$DESKTOP\${DISPLAY}.lnk"
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "${DIRKEY}"
  DeleteRegKey /ifempty HKCU "Software\${PUBLISHER}"
SectionEnd
