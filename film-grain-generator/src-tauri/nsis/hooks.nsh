; FilmGrainPro NSIS installer hooks (adapted from the canonical TeacherPro NSIS template).
;
; This file is included by Tauri before the generated product defines, so
; functions below use literal product/publisher names and TAURIDIR only.
;
; It provides:
;   - legacy publisher ("filmgrain") registry compatibility for FilmGrainPro NSIS installs
;   - clean shutdown of FilmGrainPro and a legacy film-grain-generator.exe
;   - removal of a legacy NSIS "Film Grain Generator" installation (<= 2.1.0)
;   - Start Menu folder shortcuts (app + Uninstall) under Programs\FilmGrainPro\
;   - removal of legacy root/desktop shortcuts, stale legacy exe and registry keys

Var FilmGrainProLegacyDir
Var FilmGrainProLegacyUninstallString
Var FilmGrainProLegacyUninstallExitCode

; Called from installer.nsi .onInit before RestorePreviousInstallLocation.
; Copies the previous install directory from the legacy publisher key into the
; new publisher key so Tauri's reinstall/uninstall flow sees the same path.
Function FilmGrainProMigrateLegacyRegistry
  ReadRegStr $0 HKCU "Software\Panagiotis Smponias\FilmGrainPro" ""
  ${If} $0 != ""
    Return
  ${EndIf}

  ; Same product name (v2.1.1 - v2.3.6) stored its install directory under the
  ; default publisher ("filmgrain", the second identifier segment).
  ReadRegStr $0 HKCU "Software\filmgrain\FilmGrainPro" ""
  ${If} $0 == ""
    Return
  ${EndIf}

  WriteRegStr HKCU "Software\Panagiotis Smponias\FilmGrainPro" "" $0

  ReadRegStr $1 HKCU "Software\filmgrain\FilmGrainPro" "Installer Language"
  ${If} $1 != ""
    WriteRegStr HKCU "Software\Panagiotis Smponias\FilmGrainPro" "Installer Language" $1
  ${EndIf}
FunctionEnd

; Removes a legacy NSIS installation that used the old product name
; "Film Grain Generator" (v1.0.0 - v2.1.0). That install has its own ARP entry
; and install directory, so the new FilmGrainPro installer would otherwise not
; replace it and Apps & Features would list both versions.
Function FilmGrainProRemoveLegacyNsis
  ReadRegStr $FilmGrainProLegacyUninstallString HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Film Grain Generator" "UninstallString"
  ${If} $FilmGrainProLegacyUninstallString == ""
    Return
  ${EndIf}

  ReadRegStr $FilmGrainProLegacyDir HKCU "Software\filmgrain\Film Grain Generator" ""
  ${If} $FilmGrainProLegacyDir == ""
    StrCpy $FilmGrainProLegacyDir "$LOCALAPPDATA\Film Grain Generator"
  ${EndIf}

  ClearErrors
  StrCpy $FilmGrainProLegacyUninstallExitCode 0
  ; Run the legacy NSIS uninstaller silently and in place so ExecWait does not
  ; return before the uninstaller copy finishes. The ARP UninstallString is
  ; quoted, so appending /S preserves paths containing spaces.
  ExecWait '$FilmGrainProLegacyUninstallString /S _?=$FilmGrainProLegacyDir' $FilmGrainProLegacyUninstallExitCode
  ${IfThen} ${Errors} ${|} StrCpy $FilmGrainProLegacyUninstallExitCode 2 ${|}
  ${If} $FilmGrainProLegacyUninstallExitCode <> 0
    MessageBox MB_ICONSTOP "Could not uninstall the legacy Film Grain Generator installation (exit code $FilmGrainProLegacyUninstallExitCode). Remove it from Apps & Features and run this installer again." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}

  ; Clean up whatever the legacy uninstaller could not remove.
  Delete "$FilmGrainProLegacyDir\uninstall.exe"
  RMDir "$FilmGrainProLegacyDir"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Film Grain Generator"
  DeleteRegKey HKCU "Software\filmgrain\Film Grain Generator"
  DeleteRegKey /ifempty HKCU "Software\filmgrain"
  Delete "$SMPROGRAMS\Film Grain Generator.lnk"
  Delete "$DESKTOP\Film Grain Generator.lnk"
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  ; Close the app first: the current executable and the legacy main binary name
  ; (film-grain-generator.exe, used through v2.3.1) in the install directory.
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  !insertmacro CheckIfAppIsRunning "$INSTDIR\film-grain-generator.exe" "FilmGrainPro (legacy)"

  ; Close a running legacy "Film Grain Generator" process if its install exists.
  ReadRegStr $FilmGrainProLegacyDir HKCU "Software\filmgrain\Film Grain Generator" ""
  ${If} $FilmGrainProLegacyDir == ""
    StrCpy $FilmGrainProLegacyDir "$LOCALAPPDATA\Film Grain Generator"
  ${EndIf}
  !insertmacro CheckIfAppIsRunning "$FilmGrainProLegacyDir\film-grain-generator.exe" "Film Grain Generator"

  ; Remove the legacy NSIS "Film Grain Generator" installation (<= 2.1.0).
  Call FilmGrainProRemoveLegacyNsis

  ; Fallback: remove a legacy WiX MSI installation here too. Interactive and
  ; passive installs already uninstall it from the reinstall page, so this
  ; usually finds nothing; it covers silent installs where pages are skipped.
  Call FindWixInstall
  ${If} $WixSearchResult != ""
    StrCpy $UninstallCommand $WixFoundUninstallCommand
    Call NormalizeMsiUninstallCommand
    ExecWait '$UninstallCommand' $UninstallExitCode
    ${IfThen} ${Errors} ${|} StrCpy $UninstallExitCode 2 ${|}
    ${If} $UninstallExitCode <> 0
    ${AndIf} $UninstallExitCode <> 1605
    ${AndIf} $UninstallExitCode <> 3010
      MessageBox MB_ICONSTOP "Could not uninstall the previous MSI installation (exit code $UninstallExitCode). Remove FilmGrainPro from Apps & Features and run this installer again."
      SetErrorLevel 2
      Quit
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Standard Start Menu layout: Programs\FilmGrainPro\FilmGrainPro.lnk and
  ; Programs\FilmGrainPro\Uninstall FilmGrainPro.lnk.
  ; Respect /NS and /UPDATE the same way Tauri's shortcut helper does.
  ${If} $NoShortcutMode <> 1
  ${AndIf} $UpdateMode <> 1
    ${If} $AppStartMenuFolder != ""
      StrCpy $0 $AppStartMenuFolder 1
      ${If} $0 != ">"
        CreateDirectory "$SMPROGRAMS\$AppStartMenuFolder"
        ; Upgrades from releases that used a root Start Menu shortcut migrate
        ; that shortcut first and remove it below, so make sure the folder
        ; shortcut exists too.
        ${IfNot} ${FileExists} "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
          CreateShortcut "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
          !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
        ${EndIf}
        CreateShortcut "$SMPROGRAMS\$AppStartMenuFolder\Uninstall ${PRODUCTNAME}.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\uninstall.exe" 0
      ${EndIf}
    ${EndIf}
  ${EndIf}

  ; Remove the old root Start Menu shortcut if it points at this app or the
  ; legacy executable in this install directory.
  !insertmacro IsShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 = 1
    !insertmacro UnpinShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}
  !insertmacro IsShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\film-grain-generator.exe"
  Pop $0
  ${If} $0 = 1
    !insertmacro UnpinShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}

  ; Remove a legacy desktop shortcut if it still points at the legacy binary.
  !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\film-grain-generator.exe"
  Pop $0
  ${If} $0 = 1
    !insertmacro UnpinShortcut "$DESKTOP\${PRODUCTNAME}.lnk"
    Delete "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}

  ; Remove old-product-name shortcuts and any stale legacy main binary.
  Delete "$SMPROGRAMS\Film Grain Generator.lnk"
  Delete "$DESKTOP\Film Grain Generator.lnk"
  Delete "$INSTDIR\film-grain-generator.exe"

  ; Remove legacy publisher registry keys. The install location and installer
  ; language were already migrated in .onInit.
  DeleteRegKey HKCU "Software\filmgrain\FilmGrainPro"
  DeleteRegKey HKCU "Software\filmgrain\Film Grain Generator"
  DeleteRegKey /ifempty HKCU "Software\filmgrain"
  ; Remove the legacy product-name ARP key if the old uninstaller left it behind.
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Film Grain Generator"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ${If} $AppStartMenuFolder == ""
      !insertmacro MUI_STARTMENU_GETFOLDER Application $AppStartMenuFolder
    ${EndIf}
    ${If} $AppStartMenuFolder != ""
      Delete "$SMPROGRAMS\$AppStartMenuFolder\Uninstall ${PRODUCTNAME}.lnk"
      RMDir "$SMPROGRAMS\$AppStartMenuFolder"
    ${EndIf}
    Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    Delete "$SMPROGRAMS\Film Grain Generator.lnk"
    Delete "$DESKTOP\Film Grain Generator.lnk"
  ${EndIf}
  DeleteRegKey HKCU "Software\filmgrain\FilmGrainPro"
  DeleteRegKey HKCU "Software\filmgrain\Film Grain Generator"
  DeleteRegKey /ifempty HKCU "Software\filmgrain"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Film Grain Generator"
!macroend
