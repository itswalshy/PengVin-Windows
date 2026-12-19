Unicode True
RequestExecutionLevel user
!include MUI2.nsh
!include x64.nsh
Name "PengVIn Inspector"
OutFile "dist/Launcher.exe"
InstallDir "$LOCALAPPDATA\Programs\PengVIn Inspector"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengVInInspector"
AutoCloseWindow true
VIProductVersion "0.1.1.0"
VIAddVersionKey "ProductName" "PengVIn Inspector"
VIAddVersionKey "FileDescription" "PengVIn Inspector installer"
VIAddVersionKey "FileVersion" "0.1.1"
VIAddVersionKey "LegalCopyright" "PengVIn contributors"
!define MUI_WELCOMEPAGE_TITLE "Install PengVIn Inspector"
!define MUI_WELCOMEPAGE_TEXT "Check your graphics hardware, review frame times and create display profiles. This preview cannot start the game.$\r$\n$\r$\nChoose Install to set up the app for your Windows account and open it automatically. You can find it again in Start.$\r$\n$\r$\nIf an earlier version is open, close it first."
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ShowInstallButton
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Function ShowInstallButton
 GetDlgItem $0 $HWNDPARENT 1
 SendMessage $0 ${WM_SETTEXT} 0 "STR:&Install"
FunctionEnd
Function .onInit
 ${IfNot} ${RunningX64}
 MessageBox MB_OK "64-bit Windows is required."
 Abort
 ${EndIf}
FunctionEnd
Function .onInstSuccess
 IfSilent done
 Exec '"$INSTDIR\pengvin-inspector.exe"'
 IfErrors 0 done
 MessageBox MB_ICONEXCLAMATION|MB_OK "Setup finished, but the app could not open. Search Start for PengVIn Inspector."
 done:
FunctionEnd
Section
 SetOverwrite on
 SetOutPath "$INSTDIR"
 File "dist/pengvin-inspector.exe"
 File "LICENSE"
 File "THIRD-PARTY.md"
 File "UPSTREAM.md"
 File "README.md"
 File "dist/NOTICES.txt"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$SMPROGRAMS\PengVIn Inspector.lnk" "$INSTDIR\pengvin-inspector.exe"
 WriteRegStr HKCU "${KEY}" "DisplayName" "PengVIn Inspector"
 WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\pengvin-inspector.exe"
 WriteRegDWORD HKCU "${KEY}" "NoModify" 1
 WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
 WriteRegStr HKCU "${KEY}" "DisplayVersion" "0.1.1"
 WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section Uninstall
 Delete "$SMPROGRAMS\PengVIn Inspector.lnk"
 Delete "$INSTDIR\pengvin-inspector.exe"
 Delete "$INSTDIR\Uninstall.exe"
 Delete "$INSTDIR\LICENSE"
 Delete "$INSTDIR\THIRD-PARTY.md"
 Delete "$INSTDIR\UPSTREAM.md"
 Delete "$INSTDIR\README.md"
 Delete "$INSTDIR\NOTICES.txt"
 DeleteRegKey HKCU "${KEY}"
 RMDir "$INSTDIR"
SectionEnd
