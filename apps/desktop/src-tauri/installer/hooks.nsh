; Hooks into the NSIS template of tauri-bundler.

; The template's "delete app data" box only removes the folders named after the identifier.
; Fudy keeps its notes in %APPDATA%\Fudy (docs/06-kien-truc.md), so remove that one here,
; and only on request. An update must never touch notes, whatever else was asked.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RmDir /r "$APPDATA\Fudy"
  ${EndIf}
!macroend
