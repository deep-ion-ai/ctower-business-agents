import { invoke } from "@tauri-apps/api/core";

/**
 * O comando `cba` no terminal (#493), espelho do `SituacaoComando`
 * (`ui/src-tauri/src/comando_terminal.rs`, campos em camelCase).
 */
export interface SituacaoComando {
  /** O app sabe instalar o comando neste sistema (macOS e Linux); `false` no Windows. */
  disponivel: boolean;
  /**
   * O comando aponta para este executável (`~/.local/bin/cba`); no Windows, a pasta do
   * app está no PATH.
   */
  instalado: boolean;
  /** Onde fica o comando, como `/Users/ana/.local/bin/cba`. */
  caminho: string | null;
  /** Um terminal novo acha o comando (pelo PATH atual ou pelo perfil do shell). */
  noPath: boolean;
  /** Perfil do shell que a instalação acabou de alterar, como `/Users/ana/.zprofile`. */
  perfilAlterado?: string;
}

export interface ApiComandoTerminal {
  situacao(): Promise<SituacaoComando>;
  /** Instala (ou refaz) o comando; falha com a mensagem do backend. */
  instalar(): Promise<SituacaoComando>;
}

export const apiComandoTerminalTauri: ApiComandoTerminal = {
  situacao: () => invoke("situacao_comando_terminal_app"),
  instalar: () => invoke("instalar_comando_terminal_app"),
};
