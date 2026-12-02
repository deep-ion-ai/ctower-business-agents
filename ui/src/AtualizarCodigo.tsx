import { useState } from "react";
import { mensagemDe } from "./analise";
import { Alerta, Secao } from "./componentes";
import type { PropsConfigProjeto } from "./ConfigProjeto";

/**
 * Atualização do código ao iniciar uma sessão (#434): numa análise nova, antes da
 * primeira conversa, o app busca o remoto e avança cada clone só por fast-forward.
 * Preferência do projeto, ligada por padrão; desligada, o código fica como está.
 */
export function AtualizarCodigo({
  api,
  projeto,
  aoMudar,
}: Pick<PropsConfigProjeto, "api" | "projeto" | "aoMudar">) {
  const [ligado, setLigado] = useState(projeto.atualizarCodigo ?? true);
  const [salvando, setSalvando] = useState(false);
  const [falha, setFalha] = useState<string | null>(null);
  const salvar = api.salvarAtualizarCodigo;

  const alternar = (valor: boolean) => {
    if (!salvar) return;
    setSalvando(true);
    setFalha(null);
    salvar(projeto.id, valor)
      .then((gravado) => {
        setLigado(gravado);
        aoMudar();
      })
      .catch((e: unknown) => setFalha(mensagemDe(e)))
      .finally(() => setSalvando(false));
  };

  return (
    <Secao titulo="Atualização do código" nivel={4} className="atualizar-codigo">
      <label className="check">
        <input
          type="checkbox"
          checked={ligado}
          disabled={salvando || !salvar}
          onChange={(e) => alternar(e.target.checked)}
        />{" "}
        Atualizar o código ao iniciar uma sessão
      </label>
      <p className="muted">
        Numa análise nova, antes da primeira conversa, o app busca o repositório remoto e avança
        a pasta só quando é seguro: clone na branch cadastrada e sem alterações locais. Retomar
        uma conversa nunca muda o código.
      </p>
      {falha && <Alerta tom="erro" titulo={falha} />}
    </Secao>
  );
}
