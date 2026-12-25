; The Windows installer, for this user only, over the place version 1.0.0 used.
; Use: makensis -DFROM=folder\Isocratic -DVERSION=2.0.0 -DOUT=Isocratic_2.0.0_x64-setup.exe windows.nsi
Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
Name "Isocratic"
OutFile "${OUT}"
Icon "icon.ico"
UninstallIcon "icon.ico"
InstallDir "$LOCALAPPDATA\Isocratic"
!define GONE "Software\Microsoft\Windows\CurrentVersion\Uninstall\Isocratic"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section
  SetOutPath "$INSTDIR"
  Delete "$INSTDIR\isocratic-desktop.exe"
  RMDir /r "$INSTDIR\page"
  File "${FROM}\Isocratic.exe"
  File "${FROM}\WebView2Loader.dll"
  File /r "${FROM}\page"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Isocratic.lnk" "$INSTDIR\Isocratic.exe"
  WriteRegStr HKCU "Software\Classes\.isocratic" "" "Isocratic project"
  WriteRegStr HKCU "Software\Classes\Isocratic project" "" "Isocratic project"
  WriteRegStr HKCU "Software\Classes\Isocratic project\DefaultIcon" "" "$INSTDIR\Isocratic.exe,0"
  WriteRegStr HKCU "Software\Classes\Isocratic project\shell\open\command" "" '"$INSTDIR\Isocratic.exe" "%1"'
  WriteRegStr HKCU "${GONE}" "DisplayName" "Isocratic"
  WriteRegStr HKCU "${GONE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${GONE}" "DisplayIcon" "$INSTDIR\Isocratic.exe"
  WriteRegStr HKCU "${GONE}" "Publisher" "Zayd Khan"
  WriteRegStr HKCU "${GONE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${GONE}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\Isocratic.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  RMDir /r "$INSTDIR\page"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Isocratic.lnk"
  DeleteRegKey HKCU "Software\Classes\.isocratic"
  DeleteRegKey HKCU "Software\Classes\Isocratic project"
  DeleteRegKey HKCU "${GONE}"
SectionEnd
