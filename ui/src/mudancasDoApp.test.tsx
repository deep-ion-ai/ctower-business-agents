import { act, render, renderHook, waitFor } from "@testing-library/react";
import type { AvisoAnalise } from "./analise";
import { ProvedorConexoes } from "./ConexoesContexto";
import { DIARIO_DO_APP, useMudancasDoApp, type MudancaDoApp } from "./mudancasDoApp";
import { apiConexoesFalsa } from "./test/conexoesFalso";

/** Vigia falsa: guarda quem assinou cada "projeto" e devolve a função que para. */
function vigiaFalsa() {
  const assinantes: { projeto: string; f: (a: AvisoAnalise) => void }[] = [];
  const parar = vi.fn();
  const vigiar = vi.fn((projeto: string, f: (a: AvisoAnalise) => void) => {
    assinantes.push({ projeto, f });
    return Promise.resolve(parar);
  });
  const avisar = (a: AvisoAnalise) => assinantes.forEach((s) => s.f(a));
  return { vigiar, parar, avisar, assinantes };
}

const mudanca = (m: string): AvisoAnalise => ({ tipo: "mudanca", analise: "", mudanca: m, versao: 0 });

function montar(mudancas: MudancaDoApp[] = ["conexoes"]) {
  const vigia = vigiaFalsa();
  const aoMudar = vi.fn();
  const r = renderHook(() => useMudancasDoApp(mudancas, aoMudar, vigia.vigiar));
  return { ...vigia, aoMudar, ...r };
}

describe("useMudancasDoApp (#493)", () => {
  it("assina o diário do app uma vez, mesmo com a lista nova a cada render", async () => {
    const { vigiar, rerender } = montar(["projetos", "configuracao"]);
    await waitFor(() => expect(vigiar).toHaveBeenCalledTimes(1));
    expect(vigiar).toHaveBeenCalledWith(DIARIO_DO_APP, expect.any(Function));
    expect(DIARIO_DO_APP).toBe("_app");
    rerender();
    rerender();
    expect(vigiar).toHaveBeenCalledTimes(1);
  });

  it("relê nas mudanças pedidas e no reinício; ignora as outras", async () => {
    const { vigiar, avisar, aoMudar } = montar(["projetos", "configuracao"]);
    await waitFor(() => expect(vigiar).toHaveBeenCalled());

    act(() => avisar(mudanca("conexoes")));
    act(() => avisar(mudanca("afirmacao")));
    expect(aoMudar).not.toHaveBeenCalled();

    act(() => avisar(mudanca("projetos")));
    expect(aoMudar).toHaveBeenCalledTimes(1);
    act(() => avisar(mudanca("configuracao")));
    expect(aoMudar).toHaveBeenCalledTimes(2);
    act(() => avisar({ tipo: "reinicio" }));
    expect(aoMudar).toHaveBeenCalledTimes(3);
  });

  it("para a vigia ao desmontar e não reage depois", async () => {
    const { vigiar, avisar, aoMudar, parar, unmount } = montar();
    await waitFor(() => expect(vigiar).toHaveBeenCalled());
    unmount();
    expect(parar).toHaveBeenCalledTimes(1);
    act(() => avisar(mudanca("conexoes")));
    expect(aoMudar).not.toHaveBeenCalled();
  });

  it("desmontado antes de a vigia responder, para a vigia assim que ela chega", async () => {
    const parar = vi.fn();
    let responder: (p: () => void) => void = () => undefined;
    const vigiar = vi.fn(
      () =>
        new Promise<() => void>((r) => {
          responder = r;
        }),
    );
    const { unmount } = renderHook(() => useMudancasDoApp(["conexoes"], vi.fn(), vigiar));
    await waitFor(() => expect(vigiar).toHaveBeenCalled());
    unmount();
    await act(async () => responder(parar));
    expect(parar).toHaveBeenCalledTimes(1);
  });

  it("sem o Tauri (a vigia falha), não faz nada", async () => {
    const vigiar = vi.fn(() => {
      throw new Error("window.__TAURI_INTERNALS__ is undefined");
    });
    const aoMudar = vi.fn();
    const { unmount } = renderHook(() => useMudancasDoApp(["conexoes"], aoMudar, vigiar));
    await waitFor(() => expect(vigiar).toHaveBeenCalled());
    unmount();
    expect(aoMudar).not.toHaveBeenCalled();
  });

  it("o provedor de conexões relê a lista quando as conexões mudam", async () => {
    const api = apiConexoesFalsa();
    const vigia = vigiaFalsa();
    render(
      <ProvedorConexoes api={api} vigiar={vigia.vigiar}>
        <span />
      </ProvedorConexoes>,
    );
    await waitFor(() => expect(api.listarConexoes).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(vigia.vigiar).toHaveBeenCalledWith("_app", expect.any(Function)));

    await act(async () => vigia.avisar(mudanca("projetos")));
    expect(api.listarConexoes).toHaveBeenCalledTimes(1);

    await act(async () => vigia.avisar(mudanca("conexoes")));
    await waitFor(() => expect(api.listarConexoes).toHaveBeenCalledTimes(2));
    await act(async () => vigia.avisar({ tipo: "reinicio" }));
    await waitFor(() => expect(api.listarConexoes).toHaveBeenCalledTimes(3));
  });
});
