import { eAviso, type ResultadoAtualizacao } from "./codigoDaSessao";

const AVISO_INDICE =
  "O índice do código e a conferência das evidências estão sendo atualizados em segundo plano.";

/** Onde está a atualização do código da sessão (#434). */
export type EstadoCodigo =
  | { fase: "atualizando" }
  | { fase: "pulado" }
  | { fase: "pronto"; resultado: ResultadoAtualizacao }
  | { fase: "falha"; mensagem: string };

/**
 * Linha discreta, na área de estado da conversa, com a atualização do código ao
 * iniciar a sessão de uma análise nova: "Atualizando o código…" com o botão para
 * pular e, depois, o resultado de cada repositório. Com commit novo, avisa que o
 * índice é refeito em segundo plano e oferece o relatório do que mudou (#124).
 */
export function AtualizacaoCodigo({
  estado,
  aoPular,
  aoVerMudancas,
}: {
  estado: EstadoCodigo;
  aoPular: () => void;
  aoVerMudancas?: () => void;
}) {
  switch (estado.fase) {
    case "atualizando":
      return (
        <p className="muted atualizacao-codigo" role="status">
          Atualizando o código…{" "}
          <button type="button" className="link" onClick={aoPular}>
            Pular e começar com o código atual
          </button>
        </p>
      );
    case "pulado":
      return (
        <p className="muted atualizacao-codigo" role="status">
          Atualização do código pulada: a análise começa com o código atual da pasta.
        </p>
      );
    case "falha":
      return (
        <p className="muted atualizacao-codigo" role="status">
          Não foi possível atualizar o código ({estado.mensagem}); a análise usa o código atual
          da pasta.
        </p>
      );
    case "pronto": {
      const { repositorios, mudou, indiceEmSegundoPlano } = estado.resultado;
      if (repositorios.length === 0) return null;
      const varios = repositorios.length > 1;
      return (
        <div className="atualizacao-codigo" role="status" aria-label="Atualização do código">
          {repositorios.map((r) => (
            <p
              key={r.repositorio}
              className="muted"
              data-aviso={eAviso(r.situacao) ? "sim" : undefined}
              title={r.detalhe}
            >
              {varios && <strong>{r.repositorio}: </strong>}
              {r.mensagem}
            </p>
          ))}
          {mudou && (
            <p className="muted">
              {indiceEmSegundoPlano && `${AVISO_INDICE} `}
              {aoVerMudancas && (
                <button type="button" className="link" onClick={aoVerMudancas}>
                  Ver o que mudou desde a última análise
                </button>
              )}
            </p>
          )}
        </div>
      );
    }
  }
}
