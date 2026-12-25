; Tauri NSIS installer hooks for Sculpt EQ.
; Before installing, remove Sculpt EQ 0.2.x (Electron) so only one version is installed and the
; shortcuts open this one. Its saved data is kept; see remove-sculpt-eq-0.2.ps1.

; this file's folder, captured now: inside the macro __FILEDIR__ would be the generated installer's folder
!define SCULPT_HOOKS_DIR "${__FILEDIR__}"

!macro NSIS_HOOK_PREINSTALL
  InitPluginsDir
  File "/oname=$PLUGINSDIR\remove-sculpt-eq-0.2.ps1" "${SCULPT_HOOKS_DIR}\remove-sculpt-eq-0.2.ps1"
  DetailPrint "Checking for Sculpt EQ 0.2.x..."
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\remove-sculpt-eq-0.2.ps1"'
  Pop $0
!macroend
