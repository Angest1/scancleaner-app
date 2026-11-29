; Removes the Task Scheduler folder of the app before uninstalling. Updates keep the tasks.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\scancleaner.exe" --remove-scheduled-tasks'
  ${EndIf}
!macroend
