import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  apiAssistenteTauri,
  terminalDoAssistente,
  TITULO_ASSISTENTE,
  type ApiAssistente,
  type Disponibilidade,
  type MotivoAssistente,
} from "./assistente";
import { Passos, type AbrirLink } from "./ClientesIA";
import { TerminalClaude } from "./TerminalClaude";
import type { ApiTerminal } from "./terminal";
import type { TelaTerminal } from "./telaXterm";

/** O que as telas precisam para oferecer o assistente de configuração (#498). */
interface ValorAssistente {
  /** Abre o assistente (ou leva à aba dele, se já está aberto). */
  abrir: (motivo: MotivoAssistente) => void;
  /** `null` enquanto confere se o Claude Code está disponível. */
  disponibilidade: Disponibilidade | null;
  abrirLink?: AbrirLink;
}

const Contexto = createContext<ValorAssistente | null>(null);

/**
 * Oferece o assistente às telas abaixo: confere uma vez se ele pode abrir (precisa do
 * Claude Code) e repassa o pedido de abertura. Sem o provedor, os botões não aparecem.
 */
export function ProvedorAssistente({
  abrir,
  api = apiAssistenteTauri,
  abrirLink,
  children,
}: {
  abrir: (motivo: MotivoAssistente) => void;
  api?: Pick<ApiAssistente, "disponibilidade">;
  abrirLink?: AbrirLink;
  children: ReactNode;
}) {
  const [disponibilidade, setDisponibilidade] = useState<Disponibilidade | null>(null);
  useEffect(() => {
    let ativo = true;
    api
      .disponibilidade()
      .then((d) => ativo && setDisponibilidade(d))
      .catch(
        (e: unknown) =>
          ativo &&
          setDisponibilidade({
            disponivel: false,
            motivo: `Não foi possível conferir o Claude Code: ${e instanceof Error ? e.message : String(e)}`,
            orientacao: [],
          }),
      );
    return () => {
      ativo = false;
    };
  }, [api]);
  const valor = useMemo(() => ({ abrir, disponibilidade, abrirLink }), [abrir, disponibilidade, abrirLink]);
  return <Contexto.Provider value={valor}>{children}</Contexto.Provider>;
}

/**
 * Botão que abre o assistente de configuração. Sem o Claude Code (cliente Claude
 * Desktop ou `claude` não instalado), fica desabilitado com a explicação e, quando é
 * o que falta, o passo a passo para instalar; `compacto` deixa a explicação só na dica.
 */
export function BotaoAssistente({
  motivo,
  rotulo = "Configurar com o assistente",
  compacto = false,
  className = "btn",
  descricao,
}: {
  motivo: MotivoAssistente;
  rotulo?: string;
  compacto?: boolean;
  className?: string;
  /** Rótulo acessível, quando o texto do botão sozinho não diz do que se trata. */
  descricao?: string;
}) {
  const valor = useContext(Contexto);
  if (!valor) return null;
  const { abrir, disponibilidade, abrirLink } = valor;
  const indisponivel = disponibilidade !== null && !disponibilidade.disponivel;
  const botao = (
    <button
      type="button"
      className={className}
      disabled={!disponibilidade?.disponivel}
      title={indisponivel ? disponibilidade.motivo : "Abre o Claude Code, que configura o app com você pelo cba admin"}
      aria-label={descricao}
      onClick={() => abrir(motivo)}
    >
      {rotulo}
    </button>
  );
  if (compacto || !indisponivel) return botao;
  return (
    <div className="assistente-indisponivel">
      {botao}
      <p className="muted">{disponibilidade.motivo}</p>
      <Passos passos={disponibilidade.orientacao} abrirLink={abrirLink} />
    </div>
  );
}

/**
 * A aba do assistente de configuração: o terminal embutido com o Claude Code, numa
 * pasta própria fora dos projetos, com o prompt do assistente como primeira mensagem.
 */
export function TelaAssistente({
  motivo,
  apiAssistente,
  apiTerminal,
  criarTela,
}: {
  motivo: MotivoAssistente;
  /** Para testes. */
  apiAssistente?: ApiAssistente;
  /** Para testes: o terminal comum (escrever, redimensionar, encerrar). */
  apiTerminal?: ApiTerminal;
  criarTela?: () => TelaTerminal;
}) {
  // O motivo é o da abertura: clicar de novo noutro botão só traz a aba à frente.
  const [inicial] = useState(motivo);
  const api = useMemo(
    () => terminalDoAssistente(inicial, apiAssistente, apiTerminal),
    [inicial, apiAssistente, apiTerminal],
  );
  return (
    <section className="page tela-assistente" aria-label={TITULO_ASSISTENTE}>
      <div className="cab-secao">
        <h2>{TITULO_ASSISTENTE}</h2>
      </div>
      <p className="muted">
        Converse com o agente: ele confere a situação do app e configura conexões, projetos, base e
        acessos pelo <code>cba admin</code>. Comandos que só leem rodam direto; os que alteram pedem a sua
        aprovação no terminal. Nunca cole token ou senha aqui: o agente diz onde informá-los.
      </p>
      <TerminalClaude projeto="assistente-configuracao" api={api} criarTela={criarTela} />
    </section>
  );
}
