Unicode True
RequestExecutionLevel user
!include MUI2.nsh
!include x64.nsh
Name "PengVIn Inspector"
OutFile "dist/PengVIn-Inspector-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\PengVIn Inspector"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengVInInspector"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "Install PengVIn Inspector 0.1 for this Windows account. This diagnostic utility includes no game, game runtime or driver."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Function .onInit
 ${IfNot} ${RunningX64}
 MessageBox MB_OK "64-bit Windows is required."
 Abort
 ${EndIf}
FunctionEnd
Section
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
 WriteRegStr HKCU "${KEY}" "DisplayVersion" "0.1.0"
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
