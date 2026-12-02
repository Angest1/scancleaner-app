; Adds the Explorer menu of this copy, unless the user had turned it off.
!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\scancleaner.exe" --install-explorer-menu'
!macroend

; Removes the Task Scheduler folder of the app, its Explorer menu and its start with Windows
; before uninstalling. Updates keep them. The entry of another copy of the app is left alone.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\scancleaner.exe" --remove-scheduled-tasks'
    ExecWait '"$INSTDIR\scancleaner.exe" --remove-explorer-menu'
    Push $0
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ScanCleaner"
    ${If} $0 == '"$INSTDIR\scancleaner.exe" --background'
    ${OrIf} $0 == '"$INSTDIR\scancleaner.exe" --minimized-tray'
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ScanCleaner"
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "ScanCleaner"
    ${EndIf}
    Pop $0
  ${EndIf}
!macroend
