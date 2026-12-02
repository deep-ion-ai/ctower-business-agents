import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AtualizarCodigo } from "./AtualizarCodigo";
import { apiConfiguracoesFalsa, configuracoesFicticias } from "./test/configuracoesFalso";

function montar(atualizarCodigo?: boolean, api = apiConfiguracoesFalsa()) {
  const projeto = { ...configuracoesFicticias().projetos[0], atualizarCodigo };
  const aoMudar = vi.fn();
  render(<AtualizarCodigo api={api} projeto={projeto} aoMudar={aoMudar} />);
  const caixa = screen.getByRole("checkbox", { name: "Atualizar o código ao iniciar uma sessão" });
  return { api, aoMudar, caixa };
}

describe("AtualizarCodigo", () => {
  it("vem ligada por padrão (cadastro sem o campo)", () => {
    const { caixa } = montar(undefined);
    expect(caixa).toBeChecked();
  });

  it("desliga e grava a preferência do projeto", async () => {
    const { api, aoMudar, caixa } = montar(true);
    fireEvent.click(caixa);
    await waitFor(() => expect(aoMudar).toHaveBeenCalled());
    expect(api.salvarAtualizarCodigo).toHaveBeenCalledWith("faturamento-exemplo", false);
    expect(caixa).not.toBeChecked();
  });
});
