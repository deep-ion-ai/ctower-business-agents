; Ganchos do instalador NSIS do Tauri (bundle.windows.nsis.installerHooks no tauri.conf.json).
; Doc: https://v2.tauri.app/distribute/windows-installer/ (seção "Installer Hooks").
;
; Põe a pasta de instalação no PATH do usuário para que `cba --version` funcione num terminal
; novo, sem administrador: HKCU\Environment, valor `Path` (REG_EXPAND_SZ). A instalação
; acrescenta a pasta se ela ainda não estiver lá; a desinstalação tira só essa entrada.
; Os dois avisam o Windows (WM_SETTINGCHANGE "Environment") para os terminais novos verem.
;
; Mensagens (DetailPrint) só com ASCII, como o install.ps1, para não depender da
; codificação com que o makensis lê este arquivo.
;
; Sem plugins (o EnVar não vem no NSIS do Tauri): só registro, StrCpy/StrCmp e LogicLib.
; O StrCmp do NSIS não diferencia maiúsculas, então "C:\Users\Ana\..." e "c:\users\ana\..."
; contam como a mesma pasta; a entrada com barra no fim também.
;
; Limite: o NSIS trabalha com strings de até ${NSIS_MAX_STRLEN} caracteres. Se o PATH do
; usuário for maior que isso (o ReadRegStr falha) ou ficar maior com a pasta, o gancho NÃO
; mexe no PATH, para não gravar um valor truncado; só registra o motivo nos detalhes. O
; install.ps1 confere o PATH depois e cobre esse caso.

!include LogicLib.nsh
!include WinMessages.nsh

; CbaFiltraPath. Entrada: $R0 = PATH, $R1 = pasta. Saída: $R2 = o PATH sem as entradas
; iguais à pasta (as demais, inclusive vazias, ficam como estavam); $R3 = 1 se achou alguma.
; Definida duas vezes porque o desinstalador só chama funções com o prefixo "un.".
!macro CBA_DEFINE_FILTRA_PATH UN
Function ${UN}CbaFiltraPath
  Push $R4 ; o que falta percorrer
  Push $R5 ; entrada atual
  Push $R6 ; caractere atual
  Push $R7 ; posição
  Push $R8 ; entradas mantidas
  StrCpy $R2 ""
  StrCpy $R3 0
  StrCpy $R4 $R0
  StrCpy $R8 0
  ${Do}
    StrCpy $R7 0
    ${Do}
      StrCpy $R6 $R4 1 $R7
      ${If} $R6 == ""
      ${OrIf} $R6 == ";"
        ${ExitDo}
      ${EndIf}
      IntOp $R7 $R7 + 1
    ${Loop}
    StrCpy $R5 $R4 $R7
    IntOp $R7 $R7 + 1
    StrCpy $R4 $R4 "" $R7
    ${If} $R5 == $R1
    ${OrIf} $R5 == "$R1\"
      StrCpy $R3 1
    ${Else}
      ${If} $R8 = 0
        StrCpy $R2 $R5
      ${Else}
        StrCpy $R2 "$R2;$R5"
      ${EndIf}
      IntOp $R8 $R8 + 1
    ${EndIf}
  ${LoopUntil} $R6 == ""
  Pop $R8
  Pop $R7
  Pop $R6
  Pop $R5
  Pop $R4
FunctionEnd
!macroend
!insertmacro CBA_DEFINE_FILTRA_PATH ""
!insertmacro CBA_DEFINE_FILTRA_PATH "un."

Function CbaAdicionaAoPath
  Push $R0
  Push $R1
  Push $R2
  Push $R3
  Push $R4
  Push $R5
  StrCpy $R1 $INSTDIR
  ClearErrors
  ReadRegStr $R0 HKCU "Environment" "Path"
  ${If} ${Errors}
    ; Ou o valor não existe (cria), ou é longo demais para o NSIS ou de outro tipo (não mexe).
    StrCpy $R4 0
    StrCpy $R3 0
    ${Do}
      ClearErrors
      EnumRegValue $R5 HKCU "Environment" $R4
      ${If} ${Errors}
      ${OrIf} $R5 == ""
        ${ExitDo}
      ${EndIf}
      ${If} $R5 == "Path"
        StrCpy $R3 1
        ${ExitDo}
      ${EndIf}
      IntOp $R4 $R4 + 1
    ${Loop}
    ${If} $R3 = 1
      DetailPrint "PATH do usuario longo demais para o instalador; nao foi alterado. Adicione $R1 ao PATH manualmente."
    ${Else}
      WriteRegExpandStr HKCU "Environment" "Path" $R1
      SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
      DetailPrint "PATH do usuario: $R1"
    ${EndIf}
  ${Else}
    Call CbaFiltraPath
    ${If} $R3 = 1
      DetailPrint "PATH do usuario ja contem $R1"
    ${Else}
      StrLen $R4 $R0
      StrLen $R5 $R1
      IntOp $R4 $R4 + $R5
      IntOp $R4 $R4 + 2 ; o ";" e uma folga para o terminador
      ${If} $R4 >= ${NSIS_MAX_STRLEN}
        DetailPrint "PATH do usuario longo demais para o instalador; nao foi alterado. Adicione $R1 ao PATH manualmente."
      ${Else}
        ${If} $R0 == ""
          StrCpy $R0 $R1
        ${Else}
          StrCpy $R5 $R0 1 -1
          ${If} $R5 == ";"
            StrCpy $R0 "$R0$R1"
          ${Else}
            StrCpy $R0 "$R0;$R1"
          ${EndIf}
        ${EndIf}
        WriteRegExpandStr HKCU "Environment" "Path" $R0
        SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
        DetailPrint "PATH do usuario: adicionado $R1"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  Pop $R5
  Pop $R4
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

Function un.CbaTiraDoPath
  Push $R0
  Push $R1
  Push $R2
  Push $R3
  StrCpy $R1 $INSTDIR
  ClearErrors
  ReadRegStr $R0 HKCU "Environment" "Path"
  ; Sem valor, ou longo demais para ler inteiro: não mexe (regravar truncaria o PATH).
  ${IfNot} ${Errors}
    Call un.CbaFiltraPath
    ${If} $R3 = 1
      ${If} $R2 == ""
        DeleteRegValue HKCU "Environment" "Path"
      ${Else}
        WriteRegExpandStr HKCU "Environment" "Path" $R2
      ${EndIf}
      SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
      DetailPrint "PATH do usuario: removido $R1"
    ${EndIf}
  ${EndIf}
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

!macro NSIS_HOOK_POSTINSTALL
  Call CbaAdicionaAoPath
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Call un.CbaTiraDoPath
!macroend
