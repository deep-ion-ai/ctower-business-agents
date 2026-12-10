import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { ConfigComandoTerminal } from "./ConfigComandoTerminal";
import type { ApiComandoTerminal, SituacaoComando } from "./comandoTerminal";

const CAMINHO = "/Users/ana/.local/bin/cba";
const BOTAO = "Instalar o comando cba no terminal";

function situacao(parcial: Partial<SituacaoComando> = {}): SituacaoComando {
  return { disponivel: true, instalado: false, caminho: CAMINHO, noPath: false, ...parcial };
}

function montar(inicial: SituacaoComando, depois?: SituacaoComando | Error) {
  const api = {
    situacao: vi.fn(() => Promise.resolve(inicial)),
    instalar: vi.fn(() =>
      depois instanceof Error
        ? Promise.reject(depois.message)
        : Promise.resolve(depois ?? situacao({ instalado: true, noPath: true })),
    ),
  } satisfies ApiComandoTerminal;
  render(<ConfigComandoTerminal api={api} />);
  return api;
}

describe("ConfigComandoTerminal (#493)", () => {
  it("não instalado: mostra onde vai ficar e oferece instalar", async () => {
    montar(situacao());
    expect(await screen.findByText("Não instalado")).toBeInTheDocument();
    expect(screen.getByText(CAMINHO)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: BOTAO })).toBeEnabled();
    expect(screen.queryByText("cba admin --help")).not.toBeInTheDocument();
  });

  it("instalado e no PATH: mostra o caminho e o próximo passo, sem o botão", async () => {
    montar(situacao({ instalado: true, noPath: true }));
    expect(await screen.findByText("✓ Instalado")).toBeInTheDocument();
    expect(screen.getByText(CAMINHO)).toBeInTheDocument();
    expect(screen.getByText("cba admin --help")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: BOTAO })).not.toBeInTheDocument();
  });

  it("instalado fora do PATH: avisa e oferece instalar de novo", async () => {
    montar(situacao({ instalado: true, noPath: false }));
    expect(await screen.findByText("Fora do PATH")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: BOTAO })).toBeInTheDocument();
  });

  it("instala e diz para abrir um terminal novo quando o perfil do shell mudou", async () => {
    const api = montar(
      situacao(),
      situacao({ instalado: true, noPath: true, perfilAlterado: "/Users/ana/.zprofile" }),
    );
    fireEvent.click(await screen.findByRole("button", { name: BOTAO }));
    expect(api.instalar).toHaveBeenCalledTimes(1);
    const feito = await screen.findByText(/Comando instalado/);
    expect(feito).toHaveTextContent(
      `Comando instalado em ${CAMINHO}. Abra um terminal novo para usar o comando (o PATH foi acrescentado em /Users/ana/.zprofile).`,
    );
    expect(screen.queryByRole("button", { name: BOTAO })).not.toBeInTheDocument();
    expect(screen.getByText("cba admin --help")).toBeInTheDocument();
  });

  it("sem perfil alterado, não pede terminal novo", async () => {
    montar(situacao({ noPath: true }), situacao({ instalado: true, noPath: true }));
    fireEvent.click(await screen.findByRole("button", { name: BOTAO }));
    expect(await screen.findByText(/Comando instalado/)).not.toHaveTextContent(/terminal novo/);
  });

  it("a falha ao instalar aparece e o botão continua", async () => {
    montar(situacao(), new Error("não foi possível criar ~/.local/bin: permissão negada"));
    fireEvent.click(await screen.findByRole("button", { name: BOTAO }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/permissão negada/);
    await waitFor(() => expect(screen.getByRole("button", { name: BOTAO })).toBeEnabled());
    expect(screen.queryByText(/Comando instalado/)).not.toBeInTheDocument();
  });

  it("a falha ao verificar aparece", async () => {
    const api = {
      situacao: vi.fn(() => Promise.reject("comando ausente")),
      instalar: vi.fn(),
    };
    render(<ConfigComandoTerminal api={api} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("comando ausente");
    expect(screen.queryByText("Verificando o comando…")).not.toBeInTheDocument();
  });

  it("no Windows só mostra a situação: o instalador cuida do PATH", async () => {
    montar(situacao({ disponivel: false, instalado: true, noPath: true }));
    expect(await screen.findByText("O instalador pôs o cba no PATH.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: BOTAO })).not.toBeInTheDocument();
  });

  it("no Windows sem o cba no PATH, pede para reinstalar o app", async () => {
    montar(situacao({ disponivel: false, instalado: false, caminho: null }));
    expect(await screen.findByText("Reinstale o app para pôr o cba no PATH.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: BOTAO })).not.toBeInTheDocument();
  });
});
