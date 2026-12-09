import { Channel, invoke } from "@tauri-apps/api/core";
import type { Passo } from "./clientes";
import { apiTauri, type ApiTerminal, type EventoTerminal, type PedidoClaude, type Tamanho } from "./terminal";

/**
 * Espelho de `ui/src-tauri/src/assistente.rs` e de `cba_tools::assistente::Motivo`:
 * o assistente de configuração (#498), o terminal embutido sem projeto que configura
 * o app pelo `cba admin`.
 */

/** Nome da aba do terminal do assistente. */
export const TITULO_ASSISTENTE = "Assistente de configuração";

/** Por que o assistente foi aberto: vira o `{{contexto}}` do prompt. */
export type MotivoAssistente =
  | { motivo: "primeiroUso" }
  | { motivo: "geral" }
  | {
      motivo: "saude";
      projeto: string;
      nome?: string;
      passo: string;
      mensagem: string;
      orientacao?: string;
    };

/** Se o assistente pode abrir (precisa do Claude Code). */
export interface Disponibilidade {
  disponivel: boolean;
  motivo?: string;
  /** Passo a passo oficial para instalar o Claude Code, quando é o que falta. */
  orientacao: Passo[];
}

export interface ApiAssistente {
  disponibilidade(): Promise<Disponibilidade>;
  /** Abre o assistente num terminal novo; devolve o identificador do terminal. */
  abrir(
    motivo: MotivoAssistente,
    pedido: PedidoClaude,
    tamanho: Tamanho,
    aoEvento: (e: EventoTerminal) => void,
  ): Promise<number>;
}

export const apiAssistenteTauri: ApiAssistente = {
  disponibilidade: () => invoke<Disponibilidade>("disponibilidade_assistente"),
  abrir(motivo, pedido, tamanho, aoEvento) {
    const canal = new Channel<EventoTerminal>();
    canal.onmessage = aoEvento;
    return invoke<number>("abrir_assistente_configuracao", { motivo, pedido, tamanho, canal });
  },
};

/**
 * As operações do terminal embutido para a sessão do assistente: abrir vai para
 * `abrir_assistente_configuracao` (o projeto é ignorado); o resto é o terminal comum.
 */
export function terminalDoAssistente(
  motivo: MotivoAssistente,
  assistente: ApiAssistente = apiAssistenteTauri,
  terminal: ApiTerminal = apiTauri,
): ApiTerminal {
  return {
    ...terminal,
    abrir: (_projeto, pedido, tamanho, aoEvento) => assistente.abrir(motivo, pedido, tamanho, aoEvento),
  };
}
