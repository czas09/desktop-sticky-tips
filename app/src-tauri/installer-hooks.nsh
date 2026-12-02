!macro NSIS_HOOK_POSTINSTALL
  SetOutPath "$INSTDIR"
  CreateShortCut "$SMSTARTUP\桌面小贴士.lnk" "$INSTDIR\desktop-sticky-tips.exe" "" "$INSTDIR\desktop-sticky-tips.exe" 0 SW_SHOWNORMAL "" "登录 Windows 后启动桌面小贴士"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$SMSTARTUP\桌面小贴士.lnk"
!macroend
