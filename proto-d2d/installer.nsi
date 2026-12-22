; Installer for the native app, built by package.ps1:
;   makensis /DVERSION=x.y.z /DEXE=<exe> /DOUTFILE=<setup.exe> installer.nsi
; It takes over the Tauri install: same folder, same uninstall entry. The v0.5.0 updater
; runs it as `/P /UPDATE /R`. Data in %APPDATA%\SeeTaskReminder is never touched.
Unicode true
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "MUI2.nsh"

!define PRODUCT "See Task Reminder"
!define PUBLISHER "See? That's me"
!define MAIN "SeeTaskReminder.exe"
!define TAURI_MAIN "see-task-reminder.exe"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"
!define DIRKEY "Software\${PUBLISHER}\${PRODUCT}"

Name "${PRODUCT}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
InstallDir "$LOCALAPPDATA\${PRODUCT}"
InstallDirRegKey HKCU "${DIRKEY}" ""
!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"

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
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\${MAIN}"
      ${ExitDo}
    ${EndIf}
    ; a running exe cannot be opened for writing
    ClearErrors
    FileOpen $0 "$INSTDIR\${MAIN}" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    Sleep 500
    IntOp $1 $1 + 1
  ${LoopUntil} $1 >= 30
  nsExec::Exec 'taskkill /F /IM "${MAIN}"'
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
  File "/oname=icon.ico" "..\src-tauri\icons\icon.ico"
  Delete "$INSTDIR\${TAURI_MAIN}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; moves the old app's autostart to the new exe, so it does not start twice
  ExecWait '"$INSTDIR\${MAIN}" --migrate-autostart'

  CreateShortcut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\${MAIN}" "" "$INSTDIR\icon.ico"
  ${If} ${FileExists} "$DESKTOP\${PRODUCT}.lnk"
    CreateShortcut "$DESKTOP\${PRODUCT}.lnk" "$INSTDIR\${MAIN}" "" "$INSTDIR\icon.ico"
  ${EndIf}

  WriteRegStr HKCU "${DIRKEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${PRODUCT}"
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
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "${DIRKEY}"
  DeleteRegKey /ifempty HKCU "Software\${PUBLISHER}"
SectionEnd
