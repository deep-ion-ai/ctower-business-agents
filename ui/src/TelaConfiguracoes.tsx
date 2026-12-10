import { useCallback, useEffect, useRef, useState } from "react";
import { mensagemDe } from "./analise";
import { BotaoAssistente } from "./AssistenteConfiguracao";
import { Alerta } from "./componentes";
import { ConfigAparencia } from "./ConfigAparencia";
import { ConfigAssistente } from "./ConfigAssistente";
import { ConfigComandoTerminal } from "./ConfigComandoTerminal";
import { ConfigModelos } from "./ConfigModelos";
import { ConfigPastaBase } from "./ConfigPastaBase";
import { ConfigProjeto } from "./ConfigProjeto";
import { ConfigWorkflows } from "./ConfigWorkflows";
import {
  apiConfiguracoesTauri,
  type ApiConfiguracoes,
  type Configuracoes,
  type TextoEditavel,
} from "./configuracoes";
import { escolhaEfetiva, useEscolhaLembrada, type Escolha } from "./configSecoes";
import { apiComandoTerminalTauri, type ApiComandoTerminal } from "./comandoTerminal";
import { apiConexoesTauri, type ApiConexoes } from "./conexoes";
import { ProvedorConexoes } from "./ConexoesContexto";
import { DialogoConfirmacao } from "./DialogoConfirmacao";
import { EditorTexto } from "./EditorTexto";
import { EditorWorkflow, type PainelWorkflow } from "./EditorWorkflow";
import { MenuConfiguracoes } from "./MenuConfiguracoes";
import { ModalNovoProjeto } from "./ModalNovoProjeto";
import { useMudancasDoApp, type VigiarAvisos } from "./mudancasDoApp";
import { useEstadoProjetos } from "./pendenciasProjetos";
import { SecaoAcessos } from "./SecaoAcessos";
import { SecaoClones } from "./SecaoClones";
import { SecaoConexoes } from "./SecaoConexoes";
import { apiWorkflowsTauri, type ApiWorkflows, type Destino } from "./workflows";
import "./configuracoes.css";

interface PropsTela {
  api?: ApiConfiguracoes;
  /** Configurações › Workflows (#372). */
  apiWorkflows?: ApiWorkflows;
  /** Configurações › Comando no terminal (#493). */
  apiComandoTerminal?: ApiComandoTerminal;
  /**
   * Vigia do diário do app (#493): o `cba admin` no terminal mudou conexões, projetos
   * ou preferências, e a tela relê. O padrão é a do Tauri.
   */
  vigiar?: VigiarAvisos;
  /** Os projetos ou a base mudaram: as outras telas devem reler. */
  aoMudarProjetos?: () => void;
  /** O editor de textos tem (ou deixou de ter) alterações sem salvar. */
  aoPendencia?: (pendente: boolean) => void;
  /**
   * "Configurar projeto" (#319): mostra só a página deste projeto, sem o menu. Abre
   * pelo cabeçalho da Visão geral.
   */
  projetoFixo?: string;
  /** Com {@link projetoFixo}: volta à Visão geral. */
  aoVoltar?: () => void;
  /**
   * `false` tira do menu a lista de projetos (fica só "+ Novo projeto"): cada projeto
   * se configura pela Visão geral (#319).
   */
  listarProjetos?: boolean;
  /** Abre "Configurar projeto" de um projeto (sem a lista no menu, ou ao cadastrar). */
  aoConfigurarProjeto?: (projeto: string) => void;
  /** Com {@link projetoFixo}: leva às configurações do app, na seção já escolhida. */
  aoIrParaConfiguracoes?: () => void;
  /** "Refazer o primeiro uso", no cabeçalho (saiu do pé do menu lateral: #350). */
  aoRefazerPrimeiroUso?: () => void;
}

/**
 * Configurações (spec, seção 10; #191): menu lateral com App (aparência, assistente de
 * IA, acessos), Base de conhecimento (pasta, modelos e prompts, workflows das análises:
 * #372) e Projetos (um item por
 * projeto, mais “+ Novo projeto”, que abre o assistente de cadastro). O conteúdo da
 * direita mostra só a seção escolhida, lembrada ao voltar para a tela. Cada seção é um
 * componente próprio (`Config*`); aqui ficam a leitura das configurações, o editor de
 * textos embutido e a escolha da seção. As configurações se releem quando o diário do
 * app avisa que os projetos ou as preferências mudaram (ex.: `cba admin`, #493).
 */
export function TelaConfiguracoes({
  apiConexoes = apiConexoesTauri,
  ...props
}: PropsTela & { apiConexoes?: ApiConexoes }) {
  // O provedor fica por fora da tela inteira (inclusive do “Carregando”), para a
  // estrutura não mudar quando as configurações chegam.
  return (
    <ProvedorConexoes api={apiConexoes} vigiar={props.vigiar}>
      <TelaConfiguracoesSemConexoes {...props} />
    </ProvedorConexoes>
  );
}

function TelaConfiguracoesSemConexoes({
  api = apiConfiguracoesTauri,
  apiWorkflows = apiWorkflowsTauri,
  apiComandoTerminal = apiComandoTerminalTauri,
  vigiar,
  aoMudarProjetos,
  aoPendencia,
  projetoFixo,
  aoVoltar,
  listarProjetos = true,
  aoConfigurarProjeto,
  aoIrParaConfiguracoes,
  aoRefazerPrimeiroUso,
}: PropsTela) {
  const [cfg, setCfg] = useState<Configuracoes | null>(null);
  /** Texto aberto no editor embutido (caminho relativo à base). */
  const [editando, setEditando] = useState<string | null>(null);
  /** Workflow aberto no editor (#372); `destino` `null` é o padrão, só leitura. */
  const [workflow, setWorkflow] = useState<{
    tipo: string;
    destino: Destino | null;
    painel?: PainelWorkflow;
  } | null>(null);
  /** Muda a cada mudança num workflow, para a seção reler. */
  const [recargaWorkflows, setRecargaWorkflows] = useState(0);
  const [textos, setTextos] = useState<TextoEditavel[]>([]);
  const [falha, setFalha] = useState<string | null>(null);
  const [cadastrando, setCadastrando] = useState(false);
  const [lembrada, escolherAgora] = useEscolhaLembrada();
  /** Escolha à espera da confirmação de sair sem salvar “O que é analisado”. */
  const [saida, setSaida] = useState<Escolha | null>(null);
  // Alterações sem salvar: no editor de textos e na página do projeto (#192).
  const pendencias = useRef({ editor: false, projeto: false });
  const pendencia = useRef(aoPendencia);
  pendencia.current = aoPendencia;
  const avisarPendencia = useCallback((qual: "editor" | "projeto", p: boolean) => {
    pendencias.current[qual] = p;
    pendencia.current?.(pendencias.current.editor || pendencias.current.projeto);
  }, []);
  const pendenciaDoEditor = useCallback(
    (p: boolean) => avisarPendencia("editor", p),
    [avisarPendencia],
  );
  const pendenciaDoProjeto = useCallback(
    (p: boolean) => avisarPendencia("projeto", p),
    [avisarPendencia],
  );
  const escolher = useCallback(
    (e: Escolha) => {
      if (pendencias.current.projeto) setSaida(e);
      else escolherAgora(e);
    },
    [escolherAgora],
  );

  const carregar = useCallback(() => {
    api
      .configuracoes()
      .then((c) => {
        setCfg(c);
        setFalha(null);
        if (c.base) return api.textos().then(setTextos);
        setTextos([]);
      })
      .catch((e: unknown) => setFalha(mensagemDe(e)));
  }, [api]);

  useEffect(carregar, [carregar]);
  // Só relê: a gravação do próprio app também avisa, e reler não grava de novo.
  useMudancasDoApp(MUDANCAS_RELIDAS, carregar, vigiar);

  const mudou = () => {
    carregar();
    aoMudarProjetos?.();
  };

  const { noMenu, estadoDe, reverificarAmbiente, conferirProntidao, garantirProntidao } =
    useEstadoProjetos(api, cfg?.projetos ?? SEM_PROJETOS);
  const prontidao = useCallback(
    (id: string, forcar?: boolean) => (forcar ? void conferirProntidao(id) : garantirProntidao(id)),
    [conferirProntidao, garantirProntidao],
  );
  const irParaAcessos = useCallback(() => {
    if (projetoFixo !== undefined && aoIrParaConfiguracoes) {
      escolherAgora({ secao: "acessos", projeto: null });
      aoIrParaConfiguracoes();
    } else escolher({ secao: "acessos", projeto: null });
  }, [escolher, escolherAgora, projetoFixo, aoIrParaConfiguracoes]);
  /** Abre a página de um projeto: no menu, ou em "Configurar projeto" sem a lista. */
  const abrirProjeto = (id: string) => {
    if ((!listarProjetos || projetoFixo !== undefined) && aoConfigurarProjeto) aoConfigurarProjeto(id);
    else escolher({ secao: "projeto", projeto: id });
  };

  if (!cfg) {
    return (
      <section className="configuracoes page" aria-label="Configurações">
        {projetoFixo === undefined && aoRefazerPrimeiroUso && (
          // Mesmo sem as configurações lidas, o primeiro uso continua à mão.
          <div className="cab-secao">
            <h2>Configurações</h2>
            <BotaoAssistente motivo={{ motivo: "geral" }} compacto />
            <button type="button" className="btn" onClick={aoRefazerPrimeiroUso}>
              Refazer o primeiro uso
            </button>
          </div>
        )}
        {falha ? (
          <Alerta tom="erro" titulo="Não foi possível ler as configurações:">
            {falha}
          </Alerta>
        ) : (
          <p className="muted">Carregando as configurações…</p>
        )}
      </section>
    );
  }

  const fixo = projetoFixo !== undefined;
  const escolha: Escolha = fixo
    ? { secao: "projeto", projeto: projetoFixo }
    : escolhaEfetiva(lembrada, listarProjetos ? cfg.projetos : SEM_PROJETOS);
  const projeto = cfg.projetos.find((p) => p.id === escolha.projeto);

  return (
    <>
      {/* Escondida (não desmontada) enquanto o editor está aberto: ao voltar, tudo
          continua onde estava. */}
      <section
        className="configuracoes page"
        aria-label={fixo ? "Configurar projeto" : "Configurações"}
        hidden={editando !== null || workflow !== null}
      >
        {fixo ? (
          <div className="cab-secao">
            <h2>Configurar projeto</h2>
            {aoVoltar && (
              <button type="button" className="link" onClick={aoVoltar}>
                ← Visão geral
              </button>
            )}
          </div>
        ) : (
          <div className="cab-secao">
            <h2>Configurações</h2>
            <BotaoAssistente motivo={{ motivo: "geral" }} />
            {aoRefazerPrimeiroUso && (
              <button type="button" className="btn" onClick={aoRefazerPrimeiroUso}>
                Refazer o primeiro uso
              </button>
            )}
          </div>
        )}
        {falha && <Alerta tom="erro" titulo={falha} />}
        {fixo && !projeto && <Alerta tom="atencao" titulo="Este projeto não está mais cadastrado." />}
        <div className={fixo ? "config-layout config-layout-fixo" : "config-layout"}>
          {!fixo && (
            <MenuConfiguracoes
              escolha={escolha}
              projetos={noMenu}
              listarProjetos={listarProjetos}
              podeCadastrar={cfg.base !== null}
              aoEscolher={escolher}
              aoNovoProjeto={() => setCadastrando(true)}
            />
          )}
          <div className="config-conteudo">
            {escolha.secao === "aparencia" && <ConfigAparencia />}
            {escolha.secao === "assistente" && (
              <ConfigAssistente api={api} cliente={cfg.cliente} aoMudar={carregar} />
            )}
            {escolha.secao === "conexoes" && <SecaoConexoes />}
            {escolha.secao === "terminal" && <ConfigComandoTerminal api={apiComandoTerminal} />}
            {escolha.secao === "acessos" && (
              <SecaoAcessos
                api={api}
                cfg={cfg}
                aoAbrirProjeto={abrirProjeto}
                vigiar={vigiar}
              />
            )}
            {escolha.secao === "pasta" && (
              <>
                <ConfigPastaBase api={api} cfg={cfg} aoMudar={mudou} />
                <SecaoClones api={api} vigiar={vigiar} />
              </>
            )}
            {escolha.secao === "modelos" && (
              <ConfigModelos
                api={api}
                temBase={cfg.base !== null}
                textos={textos}
                aoAbrir={carregar}
                aoEditar={setEditando}
                aoEscolherBase={() => escolher({ secao: "pasta", projeto: null })}
              />
            )}
            {escolha.secao === "workflows" && (
              <ConfigWorkflows
                api={apiWorkflows}
                temBase={cfg.base !== null}
                recarga={recargaWorkflows}
                aoEditar={(tipo, destino, painel) => setWorkflow({ tipo, destino, painel })}
              />
            )}
            {escolha.secao === "projeto" && projeto && (
              <ConfigProjeto
                key={projeto.id}
                api={api}
                cfg={cfg}
                projeto={projeto}
                textos={textos}
                estado={estadoDe(projeto.id)}
                aoMudar={mudou}
                aoAbrirTexto={carregar}
                aoEditar={setEditando}
                aoReverificarAmbiente={reverificarAmbiente}
                aoConferirProntidao={prontidao}
                aoIrParaAcessos={irParaAcessos}
                aoPendencia={pendenciaDoProjeto}
              />
            )}
          </div>
        </div>
        {cadastrando && (
          <ModalNovoProjeto
            api={api}
            aoFechar={() => setCadastrando(false)}
            aoConcluir={(p) => {
              // A página do projeto novo mostra o preparo do ambiente do Claude.
              setCadastrando(false);
              abrirProjeto(p.id);
              mudou();
            }}
          />
        )}
      </section>
      {editando !== null && (
        <EditorTexto
          key={editando}
          api={api}
          arquivo={editando}
          aoSair={() => {
            setEditando(null);
            carregar();
          }}
          aoAlterado={carregar}
          aoPendencia={pendenciaDoEditor}
        />
      )}
      {workflow !== null && (
        <EditorWorkflow
          key={`${workflow.tipo}:${workflow.destino ?? "padrao"}`}
          api={apiWorkflows}
          tipo={workflow.tipo}
          destino={workflow.destino}
          painelInicial={workflow.painel}
          aoSair={() => {
            setWorkflow(null);
            setRecargaWorkflows((n) => n + 1);
          }}
          aoAlterado={() => setRecargaWorkflows((n) => n + 1)}
          aoPendencia={pendenciaDoEditor}
        />
      )}
      {saida && (
        <DialogoConfirmacao
          titulo="Sair sem salvar?"
          aoCancelar={() => setSaida(null)}
          acoes={
            <>
              <button className="btn" type="button" autoFocus onClick={() => setSaida(null)}>
                Cancelar
              </button>
              <button
                className="btn btn-danger"
                type="button"
                onClick={() => {
                  avisarPendencia("projeto", false);
                  escolherAgora(saida);
                  setSaida(null);
                }}
              >
                Descartar as alterações
              </button>
            </>
          }
        >
          <p>As alterações em “O que é analisado” ainda não foram salvas e serão perdidas.</p>
        </DialogoConfirmacao>
      )}
    </>
  );
}

const SEM_PROJETOS: Configuracoes["projetos"] = [];

/** O que relê as configurações: a lista de projetos, a base e o cliente de IA. */
const MUDANCAS_RELIDAS = ["projetos", "configuracao"] as const;
