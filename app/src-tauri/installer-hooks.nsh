!macro NSIS_HOOK_POSTINSTALL
  SetOutPath "$INSTDIR"
  CreateShortCut "$SMSTARTUP\桌面小贴士.lnk" "$INSTDIR\desktop-sticky-tips.exe" "" "$INSTDIR\desktop-sticky-tips.exe" 0 SW_SHOWNORMAL "" "登录 Windows 后启动桌面小贴士"
  ; 开始菜单快捷方式：Windows 的 toast 通知需要系统能按 AppUserModelID 找到本程序，
  ; 缺少开始菜单入口时通知会显示为来源不明。
  CreateShortCut "$SMPROGRAMS\桌面小贴士.lnk" "$INSTDIR\desktop-sticky-tips.exe" "" "$INSTDIR\desktop-sticky-tips.exe" 0 SW_SHOWNORMAL "" "桌面小贴士"
  ; 登记 AppUserModelID，让系统通知显示正确的应用名与图标
  WriteRegStr HKCU "Software\Classes\AppUserModelId\com.desktopstickytips.widget" "DisplayName" "桌面小贴士"
  WriteRegStr HKCU "Software\Classes\AppUserModelId\com.desktopstickytips.widget" "IconUri" "$INSTDIR\desktop-sticky-tips.exe"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$SMSTARTUP\桌面小贴士.lnk"
  Delete "$SMPROGRAMS\桌面小贴士.lnk"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\com.desktopstickytips.widget"
!macroend
