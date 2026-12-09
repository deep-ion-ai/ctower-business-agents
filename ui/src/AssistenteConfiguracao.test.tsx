import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AbaVisaoGeral } from "./AbaVisaoGeral";
import type { ApiAssistente, Disponibilidade, MotivoAssistente } from "./assistente";
import { BotaoAssistente, ProvedorAssistente, TelaAssistente } from "./AssistenteConfiguracao";
import { Navegacao } from "./Navegacao";
import type { ItemSaude } from "./saudeProjeto";
import { apiConhecimentoFalsa } from "./test/conhecimentoFalso";
import { apiConfiguracoesFalsa } from "./test/configuracoesFalso";
import { apiAnaliseFalsa, apiTerminalFalsa, clientesProntos, telaFalsa } from "./test/falsos";
import { MAPA } from "./test/mapaFalso";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(() => Promise.reject(new Error("fora do Tauri"))),
  Channel: vi.fn(),
}));
vi.mock("./telaXterm", () => ({ criarTelaXterm: vi.fn() }));
vi.mock("./clientes", () => ({ estadoClientes: vi.fn(() => Promise.resolve(clientesProntos())) }));

const DISPONIVEL: Disponibilidade = { disponivel: true, orientacao: [] };

function apiAssistenteFalsa(disponibilidade: Disponibilidade = DISPONIVEL) {
  const api = {
    disponibilidade: vi.fn(() => Promise.resolve(disponibilidade)),
    abrir: vi.fn(() => new Promise<number>(() => undefined)),
  } satisfies ApiAssistente;
  return api;
}

describe("BotaoAssistente", () => {
  it("não aparece fora do provedor", () => {
    render(<BotaoAssistente motivo={{ motivo: "geral" }} />);
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("abre com o motivo da entrada", async () => {
    const abrir = vi.fn();
    render(
      <ProvedorAssistente abrir={abrir} api={apiAssistenteFalsa()}>
        <BotaoAssistente motivo={{ motivo: "primeiroUso" }} />
      </ProvedorAssistente>,
    );
    const botao = screen.getByRole("button", { name: "Configurar com o assistente" });
    await waitFor(() => expect(botao).toBeEnabled());
    fireEvent.click(botao);
    expect(abrir).toHaveBeenCalledWith({ motivo: "primeiroUso" });
  });

  it("com o Claude Desktop, fica desabilitado com a explicação", async () => {
    const motivo = "O assistente de configuração roda no Claude Code, e o cliente escolhido é o Claude Desktop.";
    render(
      <ProvedorAssistente abrir={vi.fn()} api={apiAssistenteFalsa({ disponivel: false, motivo, orientacao: [] })}>
        <BotaoAssistente motivo={{ motivo: "geral" }} />
      </ProvedorAssistente>,
    );
    expect(await screen.findByText(motivo)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Configurar com o assistente" })).toBeDisabled();
  });

  it("sem o Claude Code, mostra o link para instalar", async () => {
    const abrirLink = vi.fn(() => Promise.resolve());
    const link = "https://code.claude.com/docs/pt/setup";
    render(
      <ProvedorAssistente
        abrir={vi.fn()}
        abrirLink={abrirLink}
        api={apiAssistenteFalsa({
          disponivel: false,
          motivo: "O assistente de configuração precisa do Claude Code.",
          orientacao: [{ texto: "Instale o Claude Code:", link }],
        })}
      >
        <BotaoAssistente motivo={{ motivo: "geral" }} />
      </ProvedorAssistente>,
    );
    fireEvent.click(await screen.findByRole("link", { name: link }));
    expect(abrirLink).toHaveBeenCalledWith(link);
    expect(screen.getByRole("button", { name: "Configurar com o assistente" })).toBeDisabled();
  });
});

describe("Saúde do cadastro", () => {
  const itens: ItemSaude[] = [
    {
      id: "codigo",
      estado: "problema",
      titulo: "Código",
      texto: "O repositório não foi clonado.",
      acao: "Clonar",
      aba: "codigo",
    },
    { id: "docs", estado: "ok", titulo: "Documentação", texto: "Tudo certo.", acao: "Ver", aba: "codigo" },
  ];

  it("“Resolver com o assistente” só nos passos que falharam, com o problema no motivo", async () => {
    const abrir = vi.fn();
    render(
      <ProvedorAssistente abrir={abrir} api={apiAssistenteFalsa()}>
        <AbaVisaoGeral
          itens={itens}
          aoIr={vi.fn()}
          aoIrParaAcessos={vi.fn()}
          projeto={{ id: "faturamento-exemplo", nome: "Faturamento Exemplo" }}
        />
      </ProvedorAssistente>,
    );
    const botoes = screen.getAllByRole("button", { name: /Resolver com o assistente/ });
    expect(botoes).toHaveLength(1);
    await waitFor(() => expect(botoes[0]).toBeEnabled());
    fireEvent.click(botoes[0]);
    const motivo = abrir.mock.calls[0][0] as MotivoAssistente;
    expect(motivo).toEqual({
      motivo: "saude",
      projeto: "faturamento-exemplo",
      nome: "Faturamento Exemplo",
      passo: "Código",
      mensagem: "O repositório não foi clonado.",
      orientacao: expect.stringContaining("Clonar"),
    });
  });
});

describe("TelaAssistente", () => {
  it("abre pelo comando do assistente, com o motivo e sem projeto", async () => {
    const assistente = apiAssistenteFalsa();
    const terminal = apiTerminalFalsa();
    render(
      <TelaAssistente
        motivo={{ motivo: "geral" }}
        apiAssistente={assistente}
        apiTerminal={terminal.api}
        criarTela={telaFalsa}
      />,
    );
    await waitFor(() => expect(assistente.abrir).toHaveBeenCalledTimes(1));
    expect(assistente.abrir.mock.calls[0]).toEqual(
      expect.arrayContaining([{ motivo: "geral" }, {}]),
    );
    expect(terminal.api.abrir).not.toHaveBeenCalled();
  });
});

describe("Navegação com o assistente", () => {
  it("abre uma aba só: clicar de novo leva à aba existente", async () => {
    const assistente = apiAssistenteFalsa();
    const terminal = apiTerminalFalsa();
    render(
      <Navegacao
        api={apiConhecimentoFalsa().api}
        apiAnalise={apiAnaliseFalsa().api}
        apiConfiguracoes={apiConfiguracoesFalsa()}
        apiMapa={{ mapa: () => Promise.resolve(MAPA) }}
        apiTerminal={terminal.api}
        apiAssistente={assistente}
        criarTela={telaFalsa}
        inicial={{ tipo: "assistente", motivo: { motivo: "primeiroUso" } }}
      />,
    );
    const abas = screen.getByRole("tablist", { name: "Abas abertas" });
    expect(within(abas).getByRole("tab", { name: /Assistente de configuração/ })).toBeInTheDocument();
    await waitFor(() => expect(assistente.abrir).toHaveBeenCalledTimes(1));

    // Vai a Configurações e pede o assistente de novo pelo botão do topo.
    fireEvent.click(screen.getByRole("button", { name: /Configurações/ }));
    const botao = await screen.findByRole("button", { name: "Configurar com o assistente" });
    await waitFor(() => expect(botao).toBeEnabled());
    fireEvent.click(botao);
    await waitFor(() =>
      expect(within(abas).getByRole("tab", { name: /Assistente de configuração/ })).toHaveAttribute(
        "aria-selected",
        "true",
      ),
    );
    expect(within(abas).getAllByRole("tab")).toHaveLength(1);
    expect(assistente.abrir).toHaveBeenCalledTimes(1);
  });
});
