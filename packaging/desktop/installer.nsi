Unicode true
!include "MUI2.nsh"
Name "Ovenbird"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Ovenbird"
RequestExecutionLevel user
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Section "Ovenbird"
  SetOutPath "$INSTDIR"
  File /r "${BUNDLE}\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Ovenbird"
  CreateShortcut "$SMPROGRAMS\Ovenbird\Ovenbird.lnk" "$INSTDIR\ovenbird.exe"
  CreateShortcut "$SMPROGRAMS\Ovenbird\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ovenbird" "DisplayName" "Ovenbird"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ovenbird" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\Ovenbird\Ovenbird.lnk"
  Delete "$SMPROGRAMS\Ovenbird\Uninstall.lnk"
  RMDir "$SMPROGRAMS\Ovenbird"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ovenbird"
  RMDir /r "$INSTDIR"
SectionEnd
