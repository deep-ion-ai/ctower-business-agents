import { act } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { PainelAnalise, type Abertura } from "./PainelAnalise";
import type { ApiCodigoDaSessao, CodigoNaSessao, ResultadoAtualizacao } from "./codigoDaSessao";
import {
  apiAnaliseFalsa,
  apiConversaFalsa,
  apiTerminalFalsa,
  telaFalsa,
} from "./test/falsos";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: vi.fn() }));
vi.mock("./telaXterm", () => ({ criarTelaXterm: vi.fn() }));

function repositorio(parcial: Partial<CodigoNaSessao>): CodigoNaSessao {
  return {
    repositorio: "GitHub exemplo/faturamento",
    pasta: "/codigo/faturamento",
    situacao: "atualizado",
    commitsNovos: 12,
    totalArquivos: 0,
    mensagem: "Código atualizado: 12 commits novos (abc1234 → def5678)",
    ...parcial,
  };
}

/** API cuja atualização só termina quando o teste manda. */
function apiCodigoFalsa() {
  let resolver: (r: ResultadoAtualizacao) => void = () => undefined;
  const api = {
    atualizar: vi.fn(
      () =>
        new Promise<ResultadoAtualizacao>((r) => {
          resolver = r;
        }),
    ),
    pular: vi.fn(() => Promise.resolve()),
  } satisfies ApiCodigoDaSessao;
  return { api, terminar: (r: ResultadoAtualizacao) => resolver(r) };
}

function montar(abertura: Abertura, codigo = apiCodigoFalsa()) {
  const analise = apiAnaliseFalsa();
  const terminal = apiTerminalFalsa();
  const mudancas = {
    relatorio: vi.fn(() => new Promise<never>(() => {})),
    escolherDestino: vi.fn(),
    exportarNota: vi.fn(),
    pedido: vi.fn(),
    propostas: vi.fn(() => Promise.resolve([])),
    confirmar: vi.fn(),
    descartar: vi.fn(),
  };
  render(
    <PainelAnalise
      api={analise.api}
      projeto="faturamento-exemplo"
      analise="A-0001"
      abertura={abertura}
      aoVoltar={vi.fn()}
      apiTerminal={terminal.api}
      apiConversa={apiConversaFalsa()}
      criarTela={() => telaFalsa()}
      apiCodigo={codigo.api}
      apiMudancas={mudancas}
      apiPublicacao={{
        previa: () => new Promise(() => {}),
        publicar: () => new Promise(() => {}),
      }}
    />,
  );
  return { codigo, terminal, mudancas };
}

describe("Atualização do código ao iniciar a sessão (#434)", () => {
  it("análise nova atualiza o código antes de abrir a conversa", async () => {
    const { codigo, terminal, mudancas } = montar({ tipo: "nova", promptInicial: "Inicie" });
    await waitFor(() =>
      expect(codigo.api.atualizar).toHaveBeenCalledWith("faturamento-exemplo", "A-0001"),
    );
    expect(await screen.findAllByText(/Atualizando o código…/)).not.toHaveLength(0);
    expect(terminal.api.abrir).not.toHaveBeenCalled();

    await act(async () =>
      codigo.terminar({
        desligado: false,
        repositorios: [repositorio({})],
        mudou: true,
        indiceEmSegundoPlano: true,
      }),
    );
    await waitFor(() => expect(terminal.api.abrir).toHaveBeenCalled());
    expect(terminal.aberturas[0].pedido).toEqual({ promptInicial: "Inicie" });
    expect(
      screen.getByText("Código atualizado: 12 commits novos (abc1234 → def5678)"),
    ).toBeInTheDocument();
    expect(screen.getByText(/sendo atualizados em segundo plano/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Ver o que mudou desde a última análise" }));
    expect(screen.getByRole("heading", { name: "O que mudou no código" })).toBeInTheDocument();
    expect(mudancas.relatorio).toHaveBeenCalledWith("faturamento-exemplo", null, null);
  });

  it("vários repositórios mostram o resultado de cada um", async () => {
    const { codigo } = montar({ tipo: "nova", promptInicial: "Inicie" });
    await waitFor(() => expect(codigo.api.atualizar).toHaveBeenCalled());
    await act(async () =>
      codigo.terminar({
        desligado: false,
        repositorios: [
          repositorio({
            repositorio: "GitHub exemplo/api",
            situacao: "em-dia",
            mensagem: "Código já estava atualizado",
          }),
          repositorio({
            repositorio: "GitLab fin/web",
            situacao: "alteracoes-locais",
            mensagem: "O código não foi atualizado: há alterações locais em 3 arquivos",
          }),
        ],
        mudou: false,
        indiceEmSegundoPlano: false,
      }),
    );
    expect(screen.getByText("GitHub exemplo/api:")).toBeInTheDocument();
    expect(screen.getByText("Código já estava atualizado")).toBeInTheDocument();
    expect(
      screen.getByText("O código não foi atualizado: há alterações locais em 3 arquivos"),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Ver o que mudou desde a última análise" }),
    ).toBeNull();
  });

  it("o analista pula e a conversa começa com o código atual", async () => {
    const { codigo, terminal } = montar({ tipo: "nova", promptInicial: "Inicie" });
    fireEvent.click(
      await screen.findByRole("button", { name: "Pular e começar com o código atual" }),
    );
    expect(codigo.api.pular).toHaveBeenCalledWith("faturamento-exemplo");
    await waitFor(() => expect(terminal.api.abrir).toHaveBeenCalledTimes(1));
    expect(screen.getByText(/Atualização do código pulada/)).toBeInTheDocument();
    // O resultado que chega depois não abre outra conversa.
    await act(async () =>
      codigo.terminar({
        desligado: false,
        repositorios: [
          repositorio({
            situacao: "pulado",
            mensagem: "Atualização do código pulada; a análise usa o commit abc1234",
          }),
        ],
        mudou: false,
        indiceEmSegundoPlano: false,
      }),
    );
    expect(terminal.api.abrir).toHaveBeenCalledTimes(1);
  });

  it("com a preferência desligada, nada aparece", async () => {
    const { codigo, terminal } = montar({ tipo: "nova", promptInicial: "Inicie" });
    await waitFor(() => expect(codigo.api.atualizar).toHaveBeenCalled());
    await act(async () =>
      codigo.terminar({
        desligado: true,
        repositorios: [],
        mudou: false,
        indiceEmSegundoPlano: false,
      }),
    );
    await waitFor(() => expect(terminal.api.abrir).toHaveBeenCalled());
    expect(screen.queryByLabelText("Atualização do código")).toBeNull();
  });

  it("reabrir uma análise nunca atualiza o código", async () => {
    const { codigo } = montar({ tipo: "reabrir" });
    expect(await screen.findByText(/Nenhuma conversa aberta nesta análise/)).toBeInTheDocument();
    expect(codigo.api.atualizar).not.toHaveBeenCalled();
  });
});
