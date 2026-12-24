; What our installer does besides what every Tauri installer does. The names of the hooks and of what they use
; come from installer.nsi of tauri-bundler, so look there again when Tauri gets a new version.

; Over an older Prometheus there is nothing to ask. Without this, the installer shows five pages and suggests to
; uninstall first. Now it only shows how far it is, keeps everything, and opens Prometheus again. That is also
; what people get whose Prometheus is from before 1.12.0, which starts the installer with nothing but /UPDATE.
!macro NSIS_HOOK_PREFINISHPAGE
  Var JustUpdate

  !define MUI_CUSTOMFUNCTION_GUIINIT JustUpdateWhenOlder
  Function JustUpdateWhenOlder
    ; Prometheus started it, and says itself what it wants
    ${If} $PassiveMode = 1
      Return
    ${EndIf}
    Push $0
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $0 != ""
    ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      nsis_tauri_utils::SemverCompare "${VERSION}" $0
      Pop $0
      ${If} $0 = 1
        StrCpy $PassiveMode 1
        StrCpy $UpdateMode 1
        StrCpy $JustUpdate 1
      ${EndIf}
    ${EndIf}
    Pop $0
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $JustUpdate = 1
    Call RunMainBinary
  ${EndIf}
!macroend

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
