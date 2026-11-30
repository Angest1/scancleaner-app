; Removes the Task Scheduler folder of the app and its start with Windows before uninstalling.
; Updates keep both. The entry of another copy of the app is left alone.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\scancleaner.exe" --remove-scheduled-tasks'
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
