!define NUTBOOK_TOAST_CLSID "{C796F822-E283-4FBF-9749-6FEB8CE848E3}"
!define NUTBOOK_TOAST_APP_ID "com.hayley.nutbook"
!define NUTBOOK_TOAST_APP_KEY "Software\Classes\AppUserModelId\${NUTBOOK_TOAST_APP_ID}"
!define NUTBOOK_TOAST_COM_KEY "Software\Classes\CLSID\${NUTBOOK_TOAST_CLSID}"

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "${NUTBOOK_TOAST_APP_KEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${NUTBOOK_TOAST_APP_KEY}" "CustomActivator" "${NUTBOOK_TOAST_CLSID}"
  WriteRegStr SHCTX "${NUTBOOK_TOAST_COM_KEY}\LocalServer32" "" '$\"$INSTDIR\${MAINBINARYNAME}.exe$\" --toast-activation'
  !insertmacro MUI_STARTMENU_GETFOLDER Application $AppStartMenuFolder
  ${If} ${FileExists} "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
    ExecWait '$\"$INSTDIR\${MAINBINARYNAME}.exe$\" --configure-notification-shortcut $\"$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk$\"' $0
    ${If} $0 != 0
      DetailPrint "Could not configure the NUTBOOK Start menu notification shortcut"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ReadRegStr $0 SHCTX "${NUTBOOK_TOAST_COM_KEY}\LocalServer32" ""
  ${If} $0 == '$\"$INSTDIR\${MAINBINARYNAME}.exe$\" --toast-activation'
    DeleteRegKey SHCTX "${NUTBOOK_TOAST_COM_KEY}"
    ReadRegStr $0 SHCTX "${NUTBOOK_TOAST_APP_KEY}" "CustomActivator"
    ${If} $0 == "${NUTBOOK_TOAST_CLSID}"
      DeleteRegValue SHCTX "${NUTBOOK_TOAST_APP_KEY}" "CustomActivator"
    ${EndIf}
  ${EndIf}
!macroend
