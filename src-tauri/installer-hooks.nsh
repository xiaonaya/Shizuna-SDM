!macro NSIS_HOOK_POSTINSTALL
  ; "Open with" context menu for links. Does NOT change the default browser.
  WriteRegStr HKCU "Software\Classes\Shizuna.Url" "" "Shizuna Download URL"
  WriteRegStr HKCU "Software\Classes\Shizuna.Url" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\Shizuna.Url\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'

  WriteRegStr HKCU "Software\Classes\http\shell\ShizunaDownload" "" "用 Shizuna 下载"
  WriteRegStr HKCU "Software\Classes\http\shell\ShizunaDownload" "Icon" '"$INSTDIR\${MAINBINARYNAME}.exe",0'
  WriteRegStr HKCU "Software\Classes\http\shell\ShizunaDownload\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'

  WriteRegStr HKCU "Software\Classes\https\shell\ShizunaDownload" "" "用 Shizuna 下载"
  WriteRegStr HKCU "Software\Classes\https\shell\ShizunaDownload" "Icon" '"$INSTDIR\${MAINBINARYNAME}.exe",0'
  WriteRegStr HKCU "Software\Classes\https\shell\ShizunaDownload\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'

  WriteRegStr HKCU "Software\Classes\sdm" "" "Shizuna Protocol"
  WriteRegStr HKCU "Software\Classes\sdm" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\sdm\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Classes\Shizuna.Url"
  DeleteRegKey HKCU "Software\Classes\http\shell\ShizunaDownload"
  DeleteRegKey HKCU "Software\Classes\https\shell\ShizunaDownload"
  DeleteRegKey HKCU "Software\Classes\sdm"
!macroend
