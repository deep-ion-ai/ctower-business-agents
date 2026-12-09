import { BotaoAssistente } from "./AssistenteConfiguracao";
import { ItemLista, ListaItens } from "./componentes";
import { ABAS_DO_PROJETO, type AbaProjeto, type ItemSaude } from "./saudeProjeto";

const SIMBOLO = { ok: "✓", problema: "!", neutro: "·" } as const;

/**
 * Saúde do cadastro do projeto (#192; "Visão geral" até a #319): o checklist de saúde (código, demandas, o que o agente
 * lê, agente), cada item com a ação que leva à aba certa (ou a Acessos, quando o
 * conserto é o token global do host).
 */
export function AbaVisaoGeral({
  itens,
  aoIr,
  aoIrParaAcessos,
  projeto,
}: {
  itens: ItemSaude[];
  /** O projeto, para o "Resolver com o assistente" de um passo que falhou (#498). */
  projeto?: { id: string; nome: string };
  aoIr: (aba: AbaProjeto) => void;
  /** Leva a Configurações › Acessos (item cujo conserto é o token global do host). */
  aoIrParaAcessos: () => void;
}) {
  return (
    <ListaItens rotulo="Saúde do projeto">
      {itens.map((i) => (
        <ItemLista
          key={i.id}
          acoes={
            <>
              <button
                type="button"
                className={i.estado === "problema" ? "btn btn-sm btn-primary" : "btn btn-sm"}
                aria-label={`${i.acao}: ${i.titulo}`}
                onClick={() => (i.acessos ? aoIrParaAcessos() : aoIr(i.aba))}
              >
                {i.acao}
              </button>
              {projeto && i.estado === "problema" && (
                <BotaoAssistente
                  compacto
                  className="btn btn-sm"
                  rotulo="Resolver com o assistente"
                  descricao={`Resolver com o assistente: ${i.titulo}`}
                  motivo={{
                    motivo: "saude",
                    projeto: projeto.id,
                    nome: projeto.nome,
                    passo: i.titulo,
                    mensagem: i.texto,
                    orientacao: orientacaoDoItem(i),
                  }}
                />
              )}
            </>
          }
        >
          <div className="saude-item">
            <span className="saude-icone" data-estado={i.estado} aria-hidden="true">
              {SIMBOLO[i.estado]}
            </span>
            <div className="saude-texto">
              <strong>{i.titulo}</strong>
              <span className="muted">{i.texto}</span>
            </div>
          </div>
        </ItemLista>
      ))}
    </ListaItens>
  );
}

/** O que a tela orienta fazer num item: o botão e onde ele leva. */
function orientacaoDoItem(i: ItemSaude): string {
  const onde = i.acessos
    ? "Configurações › Acessos"
    : `aba "${ABAS_DO_PROJETO.find((a) => a.id === i.aba)?.rotulo ?? i.aba}" das configurações do projeto`;
  return `${i.acao} (${onde})`;
}
