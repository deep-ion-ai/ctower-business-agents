import { Channel, invoke } from "@tauri-apps/api/core";
import type { ProjetoResumo } from "./terminal";
import type { BancoLigado, ConsultaDados, EvidenciaDados } from "./consultasBanco";

/**
 * Espelho do estado da análise (`cba_core::analise::Analise`), no formato do arquivo
 * `A-NNNN.estado.json` (campos em snake_case), e dos comandos da tela da análise
 * (`ui/src-tauri/src/analise.rs` e `vigia.rs`, campos em camelCase).
 */
export type Fluxo =
  | "perguntar"
  | "explicar"
  | "impacto"
  | "reuniao"
  | "revisar"
  | "historias"
  | "cenarios"
  | "manual"
  | "prototipo";
export type EstadoAnalise = "criada" | "em-andamento" | "concluida" | "aprovada";
/** O rótulo do estado da análise, o mesmo em todo o app (lista, Atividades, painéis). */
export const ROTULO_ESTADO_ANALISE: Record<EstadoAnalise, string> = {
  criada: "criada",
  "em-andamento": "em andamento",
  concluida: "aguardando revisão",
  aprovada: "aprovada",
};

export type EstadoSessao = "ativa" | "aguardando-analista" | "concluida" | "encerrada";
export type Cliente = "claude-code" | "claude-desktop" | "desconhecido";
export type Confianca = "confirmado" | "inferido" | "a_confirmar";

export interface Evidencia {
  arquivo: string;
  /** Intervalo `inicio-fim`, como `71-72`. */
  linhas: string;
  trecho: string;
  hash: string;
  commit?: string | null;
  estado: "valida" | "a-revalidar";
}

export type EstadoAfirmacao =
  | { estado: "registrada" }
  | { estado: "confirmada" }
  | { estado: "incorreta"; comentario: string }
  | { estado: "aprofundar"; pedido?: string }
  | { estado: "a-revalidar" };

export type Afirmacao = {
  numero: number;
  secao: string;
  texto: string;
  /** Texto do agente, guardado quando o analista edita o texto (#37). */
  texto_original?: string | null;
  confianca: Confianca;
  evidencias: Evidencia[];
  /** Evidências de dados: resultados de consultas ao banco citados (#440). */
  dados?: EvidenciaDados[];
  /** Contestação da verificação independente de um workflow (#371): o analista decide. */
  contestacao?: Contestacao | null;
  sessao?: string | null;
  registrada_ms: number;
} & EstadoAfirmacao;

/** Contestação da verificação independente (`cba_core::conducao::Contestacao`, #371). */
export interface Contestacao {
  origem: "verificacao-independente";
  motivo: string;
  evidencias?: Evidencia[];
  registrada_ms: number;
}

/** Como a sessão conduz a análise (#371). */
export type Conducao = "simples" | "workflow";

/** Situação da execução do workflow, pelos hooks (`cba_core::conducao::SituacaoWorkflow`). */
export type SituacaoWorkflow = "rodando" | "concluido" | "falhou" | "interrompido";

/** Fase do workflow com os agentes iniciados e concluídos. */
export interface FaseWorkflow {
  titulo: string;
  iniciados: number;
  concluidos: number;
}

/** Execução do workflow da análise (`cba_core::conducao::ExecucaoWorkflow`). */
export interface ExecucaoWorkflow {
  nome: string;
  origem?: string | null;
  run_id: string;
  sessao: string;
  situacao: SituacaoWorkflow;
  fases: FaseWorkflow[];
  iniciados: number;
  concluidos: number;
  uso?: { agentes: number; agentes_com_erro: number; tokens: number; ferramentas: number; duracao_ms: number } | null;
  retomada?: boolean;
  iniciado_ms: number;
  atualizado_ms: number;
}

/**
 * Item de que o analista fez a pergunta ("Virar pergunta", `cba_core::analise::OrigemPergunta`):
 * um achado do ciclo de vida (#119) ou a relação inferida do modelo de dados (#120).
 */
export type OrigemPergunta =
  | { tipo: "achado-diagrama"; diagrama: number; achado: string }
  | { tipo: "aresta"; diagrama: number; de: string; para: string };

/** Pessoa do catálogo (#133) a quem a pergunta se dirige. */
export interface DestinoPergunta {
  slug: string;
  nome: string;
  papel?: string | null;
}

export type Pergunta = {
  numero: number;
  texto: string;
  afirmacao?: number | null;
  /** Para quem perguntar, vindo do catálogo de pessoas; sem ele o cartão mostra só o texto. */
  para?: DestinoPergunta | null;
  /** Item que virou esta pergunta (#119, #120). */
  origem?: OrigemPergunta | null;
  /** Evidências do item de origem. */
  evidencias?: Evidencia[];
  /** A resposta já foi enviada ao agente ("Enviar respostas"). */
  resposta_enviada?: boolean;
  registrada_ms: number;
} & ({ estado: "aberta" } | { estado: "respondida"; resposta: string } | { estado: "descartada" });

export interface Sugestao {
  numero: number;
  id?: string | null;
  titulo: string;
  arquivo: string;
  trecho_atual: string;
  trecho_proposto: string;
  motivo: string;
  impacto: string;
  exemplo?: string | null;
  evidencia?: Evidencia | null;
  estado: "proposta" | "aceita" | "recusada";
  registrada_ms: number;
}

export interface TermoProposto {
  numero: number;
  termo: string;
  definicao: string;
  /** Definição do agente, quando o analista a editou. */
  definicao_original?: string;
  sinonimos?: string[];
  onde_vive?: string[];
  estado: "proposto" | "aceito" | "recusado";
}

export interface Sessao {
  id: string;
  cliente: Cliente;
  estado: EstadoSessao;
  inicio_ms: number;
  fim_ms?: number | null;
}

export interface Analise {
  id: string;
  projeto: string;
  fluxo: Fluxo;
  titulo: string;
  entrada: string;
  estado: EstadoAnalise;
  documento: string;
  versao: number;
  criada_ms: number;
  atualizada_ms: number;
  sessoes: Sessao[];
  afirmacoes: Afirmacao[];
  perguntas: Pergunta[];
  sugestoes: Sugestao[];
  termos: TermoProposto[];
  /** Reunião analisada (fluxo `reuniao`), `R-0001`. */
  reuniao?: string | null;
  /** Análise de origem (fluxo `historias`), `A-0001`. */
  origem?: string | null;
  /** Histórias de usuário (fluxo `historias`, #115). */
  historias?: Historia[];
  /** Tabelas de decisão (fluxo `cenarios`, #117). */
  tabelas?: TabelaDecisao[];
  /** Cenários de teste (fluxo `cenarios`, #117). */
  cenarios?: Cenario[];
  /** Parecer de revisão (fluxo `revisar`, `cba_core::parecer::Parecer`). */
  parecer?: Parecer | null;
  /** Diagramas registrados pelo agente (#118). */
  diagramas?: Diagrama[];
  /** Funcionalidade do mapa que esta explicação documenta (`F-FAT-001`, #208). */
  funcionalidade?: string | null;
  /** Passo a passo do manual do usuário (fluxo `manual`, #272). */
  passos?: PassoManual[];
  /** Condução (#371); ausente é a simples. */
  conducao?: Conducao;
  /** Execução mais recente do workflow, pelos hooks (#371). */
  workflow?: ExecucaoWorkflow | null;
  /** Por que a análise pedida com workflow seguiu pela condução simples (#371). */
  aviso_conducao?: string | null;
  /** Protótipo de telas (fluxo `prototipo`, #381): o pedido e as telas. */
  prototipo?: PrototipoAnalise | null;
  /** Banco ligado pelo analista nesta análise (#440). */
  banco?: BancoLigado | null;
  /** Consultas ao banco pedidas pelo agente, com a decisão do analista (#440). */
  consultas?: ConsultaDados[];
}

/** Critério de aceite citado (`cba_core::prototipo::CriterioCitado`): `HU-0001/CA-2`. */
export interface CriterioCitado {
  analise: string;
  historia: string;
  criterio: number;
  texto: string;
}

/**
 * De onde vem uma tela ou um elemento (`cba_core::prototipo::Rastro`). Sem
 * fundamento nem critério, ou com pergunta em aberto, fica "a confirmar".
 */
export interface RastroTela {
  fundamentos?: Fundamento[];
  criterios?: CriterioCitado[];
  pergunta?: string | null;
}

export type TipoElemento = "campo" | "validacao" | "mensagem" | "acao";

/** Elemento de uma tela (`cba_core::prototipo::ElementoTela`), `E-<numero>`. */
export interface ElementoTela extends RastroTela {
  numero: number;
  tipo: TipoElemento;
  nome: string;
  descricao?: string | null;
  registrado_ms: number;
}

/** Tela do protótipo (`cba_core::prototipo::Tela`), `TL-<numero>`. */
export interface TelaPrototipo extends RastroTela {
  numero: number;
  nome: string;
  mudanca: "nova" | "alterada";
  motivo: string;
  elementos: ElementoTela[];
  /** HTML da tela, relativo à raiz do projeto na base; ausente enquanto não gravado. */
  html?: string | null;
  /** Ajuste pedido pelo analista, ainda não atendido (#382). */
  ajuste_pedido?: string | null;
  registrada_ms: number;
}

/** Protótipo da análise (`cba_core::prototipo::Prototipo`). */
export interface PrototipoAnalise {
  pedido?: { telas?: string[]; fidelidade?: "wireframe" | "alta_fidelidade"; fora?: string | null };
  telas?: TelaPrototipo[];
}

/** Print de tela de um passo do manual (`cba_core::manual::PrintDoPasso`). */
export interface PrintDoPasso {
  /** PNG na base, relativo à raiz do projeto. */
  arquivo: string;
  legenda: string;
  texto_alternativo: string;
}

/** Passo do manual do usuário (`cba_core::manual::PassoManual`). */
export interface PassoManual {
  numero: number;
  titulo: string;
  instrucao: string;
  tela?: string | null;
  resultado?: string | null;
  print?: PrintDoPasso | null;
  print_dispensado?: boolean;
}

/** Papel de um nó do diagrama (`cba_core::diagramas::PapelNo`). */
export type PapelNo = "etapa" | "inicio" | "fim" | "decisao";

/** Nó de um diagrama (`cba_core::diagramas::No`). */
export interface NoDiagrama {
  chave: string;
  rotulo: string;
  papel?: PapelNo;
  descricao?: string | null;
  evidencias?: Evidencia[];
  /** Ator que executa o passo (tipo `fluxo`, #120). */
  raia?: string | null;
  /** Entidade de negócio (tipo `dados`, #120). */
  entidade?: EntidadeDiagrama | null;
}

/** Entidade do modelo de dados conceitual (`cba_core::diagramas::Entidade`). */
export interface EntidadeDiagrama {
  tabela: string;
  atributos?: { nome: string; coluna: string }[];
  /** Termo do glossário que vive na tabela, ligado pelo app. */
  termo?: string | null;
}

/** Multiplicidade de uma ponta da relação (`cba_core::diagramas::Multiplicidade`). */
export type Multiplicidade = "zero_ou_um" | "um" | "zero_ou_muitos" | "um_ou_muitos";

/** Relação entre entidades (`cba_core::diagramas::Relacao`). */
export interface RelacaoDiagrama {
  de: Multiplicidade;
  para: Multiplicidade;
  origem: "chave_estrangeira" | "join";
}

/** Aresta de um diagrama (`cba_core::diagramas::Aresta`). */
export interface ArestaDiagrama {
  de: string;
  para: string;
  rotulo?: string | null;
  descricao?: string | null;
  /** Guarda da transição (ciclo de vida, #119). */
  condicao?: string | null;
  /** Efeitos colaterais da transição (#119). */
  efeitos?: string | null;
  confianca: Confianca;
  evidencias?: Evidencia[];
  /** Relação entre entidades (tipo `dados`, #120). */
  relacao?: RelacaoDiagrama | null;
}

/** Diagrama `D-<numero>` (`cba_core::diagramas::Diagrama`). */
export interface Diagrama {
  numero: number;
  tipo: "estados" | "fluxo" | "dados";
  titulo: string;
  secao: string;
  nos: NoDiagrama[];
  arestas?: ArestaDiagrama[];
  registrada_ms: number;
}

/** Código Mermaid de um diagrama, gerado pelo app como na montagem do documento. */
export interface DiagramaVisto {
  numero: number;
  mermaid: string;
  /** Achados do ciclo de vida calculados pelo app (#119). */
  achados?: AchadoDiagrama[];
}

/** Achado do ciclo de vida (`cba_core::diagramas::AchadoDiagrama`). */
export interface AchadoDiagrama {
  /** `inalcancavel:<chave>`, `sem-saida:<chave>` ou `sem-condicao:<n>`. */
  id: string;
  tipo: "inalcancavel" | "sem_saida" | "sem_condicao";
  estado?: string | null;
  /** Número da aresta, a partir de 1. */
  aresta?: number | null;
  texto: string;
  evidencias?: Evidencia[];
}

/** Característica da ISO/IEC/IEEE 29148 violada (`cba_core::qualidade`). */
export type Caracteristica =
  | "ambiguidade"
  | "verificabilidade"
  | "completude"
  | "consistencia"
  | "correcao"
  | "singularidade";
export type Severidade = "alta" | "media" | "baixa";
export type Veredito = "pronta" | "pronta_com_ressalvas" | "precisa_de_retrabalho";

export type Achado = {
  numero: number;
  caracteristica: Caracteristica;
  severidade: Severidade;
  /** Trecho do texto revisado; vazio só na completude. */
  trecho: string;
  problema: string;
  reescrita?: string | null;
  /** Regras da base (`RN-FAT-012`). */
  regras?: string[];
  evidencias: Evidencia[];
  /** Contestação da verificação independente (#371): o achado fica a revalidar. */
  contestacao?: Contestacao | null;
  registrada_ms: number;
} & ({ estado: "registrado" } | { estado: "descartado"; motivo?: string | null });

export interface AvaliacaoInvest {
  criterio: "independente" | "negociavel" | "valiosa" | "estimavel" | "pequena" | "testavel";
  resultado: "atende" | "atende_em_parte" | "nao_atende";
  justificativa: string;
}

export interface Parecer {
  achados: Achado[];
  invest?: AvaliacaoInvest[];
  veredito?: { veredito: Veredito; justificativa: string; registrada_ms: number } | null;
}

/** O que sustenta um critério (`cba_core::requisito::Fundamento`). */
export type Fundamento =
  | { tipo: "afirmacao"; ref: string; texto: string; evidencias?: unknown[] }
  | { tipo: "regra"; id: string; titulo: string; evidencias?: unknown[] };

export type SituacaoItem = "pendente" | "aceito" | "descartado";

/**
 * Marca "a revalidar" de um critério, cenário ou tabela (#169), ao lado da
 * decisão do analista (`cba_core::requisito::Revalidacao`). Com
 * `antes_de_revalidar`, a marca é da revalidação (o código citado mudou) e sai
 * sozinha quando tudo volta a conferir; sem, é do analista.
 */
export interface MarcaRevalidacao {
  estado?: "valido" | "a-revalidar";
  antes_de_revalidar?: "valido" | "a-revalidar" | null;
  /** Fundamentos (`A-0001/2`, `RN-FAT-007`) com evidência que não confere mais. */
  fundamentos_a_revalidar?: string[];
}
export type SituacaoHistoria = "pendente" | "aceita" | "descartada" | "quebrada";
export type LetraInvest =
  "independente" | "negociavel" | "valiosa" | "estimavel" | "pequena" | "testavel";

export interface Gherkin {
  dado: string;
  quando: string;
  entao: string;
}

export interface Narrativa {
  titulo: string;
  como: string;
  quero: string;
  para: string;
}

/** Critério de aceite (`cba_core::historias::Criterio`), `CA-<numero>`. */
export interface Criterio extends Gherkin, MarcaRevalidacao {
  numero: number;
  original?: Gherkin | null;
  fundamentos: Fundamento[];
  /** Pergunta de que depende (`A-0001/2`): o critério fica "a confirmar". */
  pergunta?: string | null;
  situacao: SituacaoItem;
  registrado_ms: number;
}

/** História de usuário (`cba_core::historias::Historia`), `HU-NNNN`. */
export interface Historia extends Narrativa {
  id: string;
  original?: Narrativa | null;
  criterios: Criterio[];
  invest?: { criterio: LetraInvest; motivo: string }[];
  quebra?: string | null;
  fatia_de?: string | null;
  situacao: SituacaoHistoria;
  /** O analista pediu a quebra em fatias (texto vazio: sem detalhe). */
  quebra_pedida?: string | null;
  registrada_ms: number;
}

/** Técnica de um cenário de teste (`cba_core::cenarios::Tecnica`). */
export type Tecnica =
  | "tabela_de_decisao"
  | "particao_de_equivalencia"
  | "valor_limite"
  | "negativo"
  | "excecao";

/** Evidência registrada (`cba_core::analise::Evidencia`), como o estado a guarda. */
export interface EvidenciaRegistrada {
  arquivo: string;
  linhas: string;
  trecho?: string;
  estado?: "valida" | "a-revalidar";
}

/** Tabela de decisão (`cba_core::cenarios::TabelaDecisao`), `TD-<numero>`. */
export interface TabelaDecisao extends MarcaRevalidacao {
  numero: number;
  titulo: string;
  condicoes: { texto: string; evidencias?: EvidenciaRegistrada[] }[];
  acoes: string[];
  colunas: {
    numero: number;
    /** Um valor por condição: S, N ou - (indiferente). */
    valores: ("S" | "N" | "-")[];
    acoes?: number[];
    impossivel?: string | null;
  }[];
  fundamentos: Fundamento[];
  situacao: SituacaoItem;
  registrada_ms: number;
}

/** Limite lido do código (`cba_core::cenarios::Limite`). */
export interface LimiteCenario {
  grandeza: string;
  valor: string;
  evidencias: EvidenciaRegistrada[];
  /** Parâmetro de configuração de onde o valor vem: o cenário fica "a confirmar". */
  configuracao?: string | null;
}

/** Cenário de teste (`cba_core::cenarios::Cenario`), `CT-NNNN`. */
export interface Cenario extends Gherkin, MarcaRevalidacao {
  id: string;
  tecnica: Tecnica;
  titulo: string;
  original?: (Gherkin & { titulo: string }) | null;
  valor?: string | null;
  limite?: LimiteCenario | null;
  /** Coluna da tabela de decisão que o cenário exercita. */
  coluna?: { tabela: number; coluna: number } | null;
  /** História que o cenário verifica (`HU-0001`). */
  historia?: string | null;
  fundamentos: Fundamento[];
  pergunta?: string | null;
  situacao: SituacaoItem;
  registrado_ms: number;
}

export interface SessaoVista {
  id: string;
  estado: EstadoSessao;
  cliente: Cliente;
}

export interface VistaAnalise {
  analise: Analise;
  /** Caminho absoluto do documento `A-NNNN.md`. */
  documento: string;
  sessao: SessaoVista | null;
  /** Pedido para uma conversa nova continuar a análise (`retomar_analise`). */
  promptRetomada: string;
  /** Pedido para a sessão reaberta retomar o workflow interrompido (#371). */
  promptNaSessao?: string | null;
  /** Pedido para continuar pela condução simples (#371). */
  promptSemWorkflow?: string | null;
  /** Por que levar a conversa ao Desktop está bloqueado (workflow rodando, #371). */
  bloqueioDesktop?: string | null;
  /** Mermaid de cada diagrama (#118); ausente em respostas antigas. */
  diagramas?: DiagramaVisto[];
  /**
   * Seções do documento do fluxo, na ordem do template, com o título do `.md` (#222);
   * ausente em respostas antigas.
   */
  secoes?: SecaoDocumento[];
  /**
   * Link da issue de origem no rastreador, quando a análise nasceu de uma (#403): os
   * links desse host, na entrada, abrem no navegador.
   */
  link?: string | null;
}

/** Seção do documento: o marcador que as afirmações citam e o título do `.md`. */
export interface SecaoDocumento {
  marcador: string;
  titulo: string;
}

export interface AnaliseResumo {
  id: string;
  titulo: string;
  fluxo: Fluxo;
  estado: EstadoAnalise;
  atualizadaMs: number;
  /** Demanda da base a que a análise está ligada (`D-0007`), quando há (#350). */
  demanda?: string | null;
  /** Chave da demanda no rastreador (`PROJ-123`, `#42`), quando há. */
  chave?: string | null;
  /** Link da issue no rastreador, quando a análise o guardou. */
  link?: string | null;
}

export interface AnaliseCriada {
  analise: AnaliseResumo;
  /** Pedido que faz o agente chamar `iniciar_analise` com o A-NNNN criado. */
  promptInicial: string;
}

export interface Trecho {
  arquivo: string;
  inicio: number;
  fim: number;
  /** Número da primeira linha de `linhas`. */
  primeira: number;
  linhas: string[];
  total: number;
}

/** Onde as linhas de uma evidência estão na forja do repositório. */
export interface LinkForja {
  url: string;
  forja: "github" | "gitlab";
}

export interface Situacao {
  base: string | null;
  projetos: ProjetoResumo[];
}

export interface AmbienteClaude {
  pronto: boolean;
  pendencias: string[];
}

export interface AlteracaoPreparo {
  arquivo: string;
  item:
    | { tipo: "servidorMcp"; chave: string }
    | { tipo: "confianca"; chave: string }
    | { tipo: "hook"; evento: string }
    | { tipo: "exclusaoGit"; raiz: string }
    | { tipo: "workflow"; nome: string; raiz: string }
    | { tipo: "permissaoWorkflow"; regra: string }
    | { tipo: "exclusaoWorkflows"; raiz: string };
  /**
   * "preservado": o workflow instalado foi editado à mão (ou não é do app) e fica como
   * está, sem ser sobrescrito (#370).
   */
  acao: "adicionado" | "atualizado" | "removido" | "restaurado" | "semMudanca" | "preservado";
  /**
   * Executável de outra instalação do app: em "atualizado", para onde a entrada apontava
   * antes (o plano avisa da troca); em "restaurado", para onde voltou a apontar.
   */
  outraInstalacao?: string;
}

export interface PlanoPreparo {
  diretorio: string;
  alteracoes: AlteracaoPreparo[];
  gravado: boolean;
}

/** Arquivo da pasta do projeto alterado durante uma sessão (`cba_session::alteracoes::Detalhe`). */
export interface ArquivoAlterado {
  sessao: string;
  /** Raiz do repositório (ou a pasta, fora do git). */
  pasta: string;
  /** Caminho relativo a `pasta`, com `/`. */
  caminho: string;
  tipo: "criado" | "modificado" | "removido";
  /** SHA-256 do conteúdo atual, conferido ao desfazer. */
  hashAtual: string | null;
  /** Há conteúdo de base para o diff e o desfazer (pasta no git). */
  desfazivel: boolean;
  /** Diff unificado (antes → agora). */
  diff: string | null;
  binario: boolean;
}

/** Aviso de alteração de uma análise (`alteracoes_da_analise_projeto`). */
export interface AvisoAlteracao {
  arquivos: ArquivoAlterado[];
  /** Limitações da conferência (git ausente, pasta fora do git). */
  avisos: string[];
}

/** Arquivo a desfazer ou manter. */
export interface PedidoAlteracao {
  sessao: string;
  pasta: string;
  caminho: string;
  hashAtual: string | null;
}

/** Situação da proteção opcional contra edição (`cba_session::protecao::SituacaoProtecao`). */
export interface SituacaoProtecao {
  projeto: string;
  ligada: boolean;
  completa: boolean;
  /** `.claude/settings.local.json` da primeira pasta (o de cada regra vai nela). */
  arquivo: string;
  regras: { regra: string; arquivo?: string; presente: boolean; doApp: boolean }[];
  negadasPeloHook: string[];
}

/**
 * Aviso da vigia do diário de eventos. No diário do app (projeto `_app`, #493), a
 * `mudanca` é uma das `MudancaDoApp` (`conexoes`, `projetos`, `configuracao`).
 */
export type AvisoAnalise =
  { tipo: "mudanca"; analise: string; mudanca: string; versao: number } | { tipo: "reinicio" };

/** Prompt pronto (#32): `prompts_prontos { projeto, analise }`. */
export interface PromptPronto {
  /**
   * aprofundar, resumir, criterios-de-aceite, conferir-evidencias, retomar; na análise
   * de reunião, resumir-para-o-cliente e listar-duvidas (o app filtra pelo fluxo).
   */
  id: string;
  /** Rótulo do botão. */
  rotulo: string;
  /** Dica do botão: o que o pedido faz. */
  descricao: string;
  /** O pedido, numa linha só, com as variáveis preenchidas. */
  texto: string;
}

/** Intervalo `71-72` (ou `71`) em números. */
export function intervaloDe(linhas: string): { inicio: number; fim: number } {
  const [a, b] = linhas.split("-");
  const inicio = Number(a);
  const fim = b === undefined ? inicio : Number(b);
  return { inicio, fim };
}

/** Mensagem de um erro vindo do Rust (texto) ou do JavaScript. */
/** Rótulo curto do chip de evidência: `Arquivo.java:94-98` (o caminho completo vai no title). */
export function rotuloDaEvidencia(e: { arquivo: string; linhas: string }): string {
  const nome = e.arquivo.split(/[\\/]/).pop() || e.arquivo;
  return `${nome}:${e.linhas}`;
}

export function mensagemDe(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

/** Verificação e preparo do ambiente do Claude, usados pela análise e pelo primeiro uso. */
export interface ApiAmbiente {
  verificarAmbiente(projeto: string): Promise<AmbienteClaude>;
  /** O que o preparo mudaria, sem gravar. */
  planejarPreparo(projeto: string): Promise<PlanoPreparo>;
  /** Prepara; só depois do consentimento do analista. */
  prepararAmbiente(projeto: string): Promise<PlanoPreparo>;
  /** Proteção opcional contra edição (#29); a tela de configurações (#39) também usa. */
  situacaoProtecao?(projeto: string): Promise<SituacaoProtecao>;
  /** Liga ou desliga a proteção; só depois do consentimento do analista. */
  mudarProtecao?(projeto: string, ligada: boolean): Promise<SituacaoProtecao>;
}

/** Aviso de alteração na pasta do projeto (#29). */
export interface ApiAlteracoes {
  alteracoes(projeto: string, analise: string): Promise<AvisoAlteracao>;
  /** Volta os arquivos ao início da sessão; só depois da confirmação na tela. */
  desfazer(projeto: string, analise: string, pedidos: PedidoAlteracao[]): Promise<string[]>;
  /** O analista mantém as alterações: elas saem do aviso. */
  manter(projeto: string, analise: string, pedidos: PedidoAlteracao[]): Promise<string[]>;
}

export const apiAlteracoesTauri: ApiAlteracoes = {
  alteracoes: (projeto, analise) => invoke("alteracoes_da_analise_projeto", { projeto, analise }),
  desfazer: (projeto, analise, pedidos) =>
    invoke("desfazer_alteracoes_projeto", { projeto, analise, pedidos }),
  manter: (projeto, analise, pedidos) =>
    invoke("manter_alteracoes_projeto", { projeto, analise, pedidos }),
};

/** Operações da tela da análise. A interface usa {@link apiAnaliseTauri}; os testes, uma falsa. */
export interface ApiAnalise extends ApiAmbiente {
  /** A base e os projetos (o comando devolve também os campos do primeiro uso). */
  situacao(): Promise<Situacao>;
  listarAnalises(projeto: string): Promise<AnaliseResumo[]>;
  criarAnalise(projeto: string, entrada: string, titulo?: string): Promise<AnaliseCriada>;
  carregarAnalise(projeto: string, analise: string): Promise<VistaAnalise>;
  trechoEvidencia(projeto: string, arquivo: string, inicio: number, fim: number): Promise<Trecho>;
  /** Passa a receber os avisos do projeto; devolve a função que para. */
  vigiar(projeto: string, aoAviso: (a: AvisoAnalise) => void): Promise<() => void>;
  /**
   * Confere as evidências da análise contra o código atual (#216): marca o que
   * mudou na pasta (editor, `git pull`, agente) e desmarca o que voltou. Quando muda,
   * o aviso chega pela vigia. Devolve se a análise mudou.
   */
  conferirEvidencias(projeto: string, analise: string): Promise<boolean>;
  /** Prompts prontos da análise; lista vazia se o comando não existir (antes da #32). */
  promptsProntos(projeto: string, analise: string): Promise<PromptPronto[]>;
  /**
   * Link das linhas citadas na forja do repositório que contém o arquivo (#185);
   * `null` sem repositório cadastrado ou se o comando falhar.
   */
  linkForja(
    projeto: string,
    arquivo: string,
    inicio: number,
    fim: number,
    commit?: string | null,
  ): Promise<LinkForja | null>;
}

export const apiAnaliseTauri: ApiAnalise = {
  situacao: () => invoke("situacao_app"),
  verificarAmbiente: (projeto) => invoke("verificar_ambiente_projeto", { projeto }),
  planejarPreparo: (projeto) => invoke("planejar_preparo_projeto", { projeto }),
  prepararAmbiente: (projeto) => invoke("preparar_ambiente_projeto", { projeto }),
  situacaoProtecao: (projeto) => invoke("situacao_protecao_projeto", { projeto }),
  mudarProtecao: (projeto, ligada) => invoke("mudar_protecao_projeto", { projeto, ligada }),
  listarAnalises: (projeto) => invoke("listar_analises_projeto", { projeto }),
  criarAnalise: (projeto, entrada, titulo) =>
    invoke("criar_analise_pergunta", { projeto, entrada, titulo: titulo ?? null }),
  carregarAnalise: (projeto, analise) => invoke("carregar_analise_projeto", { projeto, analise }),
  trechoEvidencia: (projeto, arquivo, inicio, fim) =>
    invoke("trecho_evidencia_projeto", { projeto, arquivo, inicio, fim }),
  conferirEvidencias: (projeto, analise) =>
    invoke("conferir_evidencias_analise", { projeto, analise }),
  async vigiar(projeto, aoAviso) {
    const canal = new Channel<AvisoAnalise>();
    canal.onmessage = aoAviso;
    const id = await invoke<number>("vigiar_analises", { projeto, canal });
    return () => {
      canal.onmessage = () => undefined;
      invoke("parar_vigia", { id }).catch(() => undefined);
    };
  },
  async promptsProntos(projeto, analise) {
    try {
      const lista = await invoke<PromptPronto[]>("prompts_prontos", { projeto, analise });
      return Array.isArray(lista) ? lista : [];
    } catch {
      // O comando chega com a #32; sem ele (ou com falha), a tela fica sem os botões.
      return [];
    }
  },
  async linkForja(projeto, arquivo, inicio, fim, commit) {
    try {
      return await invoke<LinkForja | null>("link_forja_evidencia_projeto", {
        projeto,
        arquivo,
        inicio,
        fim,
        commit: commit ?? null,
      });
    } catch {
      // Sem repositório de código cadastrado, a evidência fica sem o link.
      return null;
    }
  },
};
