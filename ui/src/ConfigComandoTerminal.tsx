import { useEffect, useState } from "react";
import { mensagemDe } from "./analise";
import type { ApiComandoTerminal, SituacaoComando } from "./comandoTerminal";
import { Alerta, BarraAcoes, Secao, Selo } from "./componentes";

/**
 * Comando no terminal (#493): o `cba` que o terminal usa para as mesmas configurações
 * desta tela (`cba admin`). No macOS e no Linux o app instala o comando em
 * `~/.local/bin` e, se preciso, acrescenta a pasta ao PATH no perfil do shell; no
 * Windows quem põe o `cba` no PATH é o instalador, e a seção só mostra a situação.
 */
export function ConfigComandoTerminal({ api }: { api: ApiComandoTerminal }) {
  const [situacao, setSituacao] = useState<SituacaoComando | null>(null);
  const [instalada, setInstalada] = useState<SituacaoComando | null>(null);
  const [ocupado, setOcupado] = useState(false);
  const [falha, setFalha] = useState<string | null>(null);

  useEffect(() => {
    let ativo = true;
    Promise.resolve()
      .then(() => api.situacao())
      .then((s) => ativo && setSituacao(s))
      .catch((e: unknown) => ativo && setFalha(mensagemDe(e)));
    return () => {
      ativo = false;
    };
  }, [api]);

  const instalar = () => {
    setOcupado(true);
    setFalha(null);
    setInstalada(null);
    api
      .instalar()
      .then((s) => {
        setSituacao(s);
        setInstalada(s);
      })
      .catch((e: unknown) => setFalha(mensagemDe(e)))
      .finally(() => setOcupado(false));
  };

  const podeInstalar = !!situacao?.disponivel && (!situacao.instalado || !situacao.noPath);

  return (
    <Secao titulo="Comando cba no terminal">
      <p className="muted">
        Com o comando <code>cba</code>, o terminal (e o agente que roda nele) muda as mesmas
        configurações desta tela: conexões, projetos e preferências.
      </p>
      {!situacao && !falha && <p className="muted">Verificando o comando…</p>}
      {situacao && <Situacao situacao={situacao} />}
      {instalada && (
        <p className="ok-text" role="status">
          Comando instalado
          {instalada.caminho && (
            <>
              {" "}
              em <code className="config-caminho">{instalada.caminho}</code>
            </>
          )}
          .
          {instalada.perfilAlterado && (
            <>
              {" "}
              Abra um terminal novo para usar o comando (o PATH foi acrescentado em{" "}
              <code className="config-caminho">{instalada.perfilAlterado}</code>).
            </>
          )}
        </p>
      )}
      {situacao?.instalado && (
        <p className="muted">
          Próximo passo: num terminal, rode <code>cba admin --help</code> para ver o que dá para
          fazer.
        </p>
      )}
      {podeInstalar && (
        <BarraAcoes
          rotulo="Ações do comando no terminal"
          principal={{
            texto: "Instalar o comando cba no terminal",
            aoEscolher: instalar,
            desabilitado: ocupado,
          }}
        />
      )}
      {falha && <Alerta tom="erro" titulo={falha} />}
    </Secao>
  );
}

function Situacao({ situacao }: { situacao: SituacaoComando }) {
  const { disponivel, instalado, caminho, noPath } = situacao;
  if (!disponivel) {
    // Windows: o instalador do app cuida do PATH.
    return (
      <p>
        {instalado
          ? "O instalador pôs o cba no PATH."
          : "Reinstale o app para pôr o cba no PATH."}
      </p>
    );
  }
  return (
    <>
      <div className="config-linha-chips">
        <Selo tom={instalado ? "concluido" : "atencao"}>
          {instalado ? "✓ Instalado" : "Não instalado"}
        </Selo>
        {instalado && !noPath && <Selo tom="atencao">Fora do PATH</Selo>}
      </div>
      {caminho && (
        <p>
          <span className="muted">{instalado ? "Instalado em" : "Será instalado em"} </span>
          <code className="config-caminho">{caminho}</code>
        </p>
      )}
      {instalado && !noPath && (
        <p className="muted">
          Um terminal novo ainda não acha o comando: instale de novo para acrescentar a pasta ao
          PATH.
        </p>
      )}
    </>
  );
}
