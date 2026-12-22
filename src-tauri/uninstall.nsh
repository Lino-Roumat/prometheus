; Removing Prometheus also takes down the fence, see fence/. Windows asks for an administrator, as it did
; when the fence was turned on. An update leaves it standing.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    Push $0
    ReadEnvStr $0 "ProgramData"
    ${If} ${FileExists} "$0\Prometheus\fence\ready.json"
      ExecShellWait "runas" "$INSTDIR\prometheus-fence.exe" "remove" SW_HIDE
    ${EndIf}
    Pop $0
  ${EndIf}
!macroend
