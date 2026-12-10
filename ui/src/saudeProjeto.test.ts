import { describe, expect, it } from "vitest";
import type { AmbienteDetalhado, ProjetoConfig } from "./configuracoes";
import type { Prontidao } from "./repositorios";
import casos from "./saudeProjeto.casos.json";
import { itensDeSaude } from "./saudeProjeto";

/**
 * Os casos compartilhados com o `cba admin projeto saude` (`src-tauri/src/saude.rs`,
 * #495): a mesma entrada dá os mesmos itens na tela e no CLI. Mudou o checklist? Mude
 * os dois lados e o `saudeProjeto.casos.json`.
 */
type Conferencia<T> = "pendente" | "falhou" | T;

function conferencia<T>(v: Conferencia<T>): T | null | undefined {
  if (v === "pendente") return undefined;
  if (v === "falhou") return null;
  return v;
}

describe("itensDeSaude: casos compartilhados com o CLI", () => {
  it.each(casos.map((c) => [c.nome, c] as const))("%s", (_, caso) => {
    const itens = itensDeSaude(caso.projeto as unknown as ProjetoConfig, {
      ambiente: conferencia(caso.ambiente as Conferencia<AmbienteDetalhado>),
      prontidao: conferencia(caso.prontidao as Conferencia<Prontidao>),
    });
    expect(JSON.parse(JSON.stringify(itens))).toStrictEqual(caso.esperado);
  });
});
