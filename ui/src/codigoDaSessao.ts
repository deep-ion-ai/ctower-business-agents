import { invoke } from "@tauri-apps/api/core";

/** Espelho de `cba_repos::atualizacao::SituacaoCodigo` (#434). */
export type SituacaoCodigo =
  | "atualizado"
  | "em-dia"
  | "alteracoes-locais"
  | "divergente"
  | "outra-branch"
  | "sem-clone"
  | "falhou"
  | "tempo-esgotado"
  | "outra-sessao"
  | "pulado";

export interface CommitUsado {
  sha: string;
  data?: string;
}

/** Espelho de `cba_repos::atualizacao::CodigoNaSessao`. */
export interface CodigoNaSessao {
  repositorio: string;
  pasta: string;
  situacao: SituacaoCodigo;
  branch?: string;
  antes?: CommitUsado;
  depois?: CommitUsado;
  commitsNovos: number;
  arquivos?: string[];
  totalArquivos: number;
  detalhe?: string;
  /** A linha para a tela, em pt-BR. */
  mensagem: string;
}

/** Espelho de `codigo_da_sessao::ResultadoAtualizacao` (app). */
export interface ResultadoAtualizacao {
  /** A preferência do projeto está desligada: nada foi feito. */
  desligado: boolean;
  repositorios: CodigoNaSessao[];
  mudou: boolean;
  indiceEmSegundoPlano: boolean;
}

/** A situação pede atenção do analista (o código não foi atualizado). */
export function eAviso(s: SituacaoCodigo): boolean {
  return s !== "atualizado" && s !== "em-dia";
}

/** Atualização do código ao iniciar a sessão numa análise nova. */
export interface ApiCodigoDaSessao {
  atualizar(projeto: string, analise: string): Promise<ResultadoAtualizacao>;
  /** O analista pulou: a atualização em curso não mexe mais na pasta. */
  pular(projeto: string): Promise<void>;
}

export const apiCodigoDaSessaoTauri: ApiCodigoDaSessao = {
  atualizar: (projeto, analise) => invoke("atualizar_codigo_sessao_app", { projeto, analise }),
  pular: (projeto) => invoke("pular_atualizacao_codigo_app", { projeto }),
};

/** Sem atualizar (testes e telas que não usam): como a preferência desligada. */
export const apiCodigoDaSessaoDesligada: ApiCodigoDaSessao = {
  atualizar: () =>
    Promise.resolve({
      desligado: true,
      repositorios: [],
      mudou: false,
      indiceEmSegundoPlano: false,
    }),
  pular: () => Promise.resolve(),
};
