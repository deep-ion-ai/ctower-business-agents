//! Receptor dos hooks do Claude Code (e da aba de código do Claude Desktop).
//!
//! O cliente de IA executa `cba hook <evento>` com o JSON do evento na entrada padrão
//! e lê a resposta na saída padrão (spec, seções 5 e 6.2). O receptor acompanha o
//! estado das sessões ([`crate::sessoes`]) e o leva para a análise ligada a cada uma
//! ([`cba_core::analise::Sessao`]), de onde o app o mostra ao vivo.
//!
//! # Regras
//!
//! - **Nunca bloqueia**, exceto pela proteção opcional e pelo `cba admin`. A resposta
//!   é sempre código 0 com um JSON válido (`{}`, ou o contexto do `SessionStart`).
//!   Entrada inválida, evento desconhecido, base inacessível ou falha ao gravar só
//!   vão para o log. Com a proteção contra edição ligada para o projeto
//!   ([`crate::protecao`]), o `PreToolUse` de `Bash` e `PowerShell` responde `deny`.
//!   Com ou sem ela, um `Bash` ou `PowerShell` que executa `cba admin`
//!   ([`crate::protecao::executa_cba_admin`]) é negado nas sessões de projeto: a
//!   administração do app não é do agente de análise (#493).
//! - **Rápido** (meta: menos de 200 ms). Os hooks ficam no `.claude/settings.local.json`
//!   da raiz de cada pasta cadastrada (#304) e só disparam nas sessões desses
//!   repositórios e pastas; numa pasta do repositório fora do cadastro (ou com hooks
//!   antigos no escopo do usuário), o receptor só lê o cadastro e sai, sem gravar
//!   nada. Dentro, só grava quando algo muda (o `PreToolUse` de uma sessão já ativa
//!   não grava).
//! - **Sem conteúdo no log** (spec, seção 9): o log registra o evento, a duração e o
//!   desfecho, nunca o JSON recebido, o identificador da sessão ou caminhos.
//!
//! # Qual projeto
//!
//! Uma sessão já registrada continua no projeto do registro. Uma nova é do projeto
//! cadastrado cuja pasta contém o `cwd` do evento ou, se não houver, o
//! `CLAUDE_PROJECT_DIR` do processo (a pasta em que a sessão começou). Uma worktree
//! do git conta como o repositório principal (`raiz_principal` de
//! [`cba_index::detectar_git`]). Os hooks não recebem o `CBA_PROJETO` do servidor
//! MCP.
//!
//! # Estados
//!
//! | Evento | Estado da sessão |
//! |---|---|
//! | `SessionStart` | concluída, à espera da mensagem (reabre uma encerrada: `claude --resume`) |
//! | `UserPromptSubmit`, `PreToolUse` | ativa |
//! | `Notification` de permissão, de pergunta ao analista ou sem tipo | aguardando o analista |
//! | `Notification` de outros tipos (`idle_prompt`, `auth_success`...) | sem mudança |
//! | `Stop` | concluída (o agente terminou a resposta), ou ativa com um workflow rodando em segundo plano (#371) |
//! | `SessionEnd` | encerrada |
//! | `PostToolUse`, `SubagentStart`, `SubagentStop` | sem mudança |
//!
//! # Workflows (#371)
//!
//! Os eventos de um workflow das análises (`cba-<tipo>`) vão para a execução gravada
//! na análise ligada à sessão ([`cba_core::conducao::ExecucaoWorkflow`]): o
//! lançamento, os agentes e o fim. Detalhes em [`workflow`].
//!
//! # Ligação com a análise
//!
//! O `PreToolUse` de uma ferramenta do servidor `cba` (`mcp__cba__<ferramenta>`)
//! com o argumento `analise` (`A-NNNN`), normalmente `iniciar_analise` ou
//! `retomar_analise`, liga a sessão àquela análise: o registro passa a citá-la e a
//! análise ganha a sessão ([`cba_core::analise::Analise::iniciar_sessao`]), com o
//! `session_id` guardado para a retomada (#28). A leitura da análise de origem da
//! análise ligada (as histórias leem a origem) não religa a sessão. Daí em diante, cada mudança de
//! estado vai também para a análise, que notifica o app pelo diário de eventos.
//!
//! # Aviso de alteração (#29)
//!
//! Numa sessão de projeto, o primeiro evento (normalmente o `SessionStart`) pede o
//! retrato das pastas do projeto, e cada `Stop` e `SessionEnd` pede a conferência
//! ([`crate::alteracoes`]). Os dois rodam num processo separado
//! (`cba fundo <tarefa> <sessao>`, [`Fundo`]): o hook só dispara e responde. O
//! `PreToolUse` de uma ferramenta que escreve espera o retrato pedido ficar pronto
//! (até [`crate::alteracoes::ESPERA_DO_RETRATO`]), para a primeira escrita da sessão
//! não ser atribuída a antes dela.
//!
//! Fontes (documentação oficial, <https://code.claude.com/docs/en/hooks.md>,
//! consultada em 2026-11-11): campos comuns (`session_id`, `cwd`, `hook_event_name`),
//! `source` do `SessionStart`, `notification_type` do `Notification`, `reason` do
//! `SessionEnd`, nome `mcp__<servidor>__<ferramenta>` no `PreToolUse`, hooks em
//! paralelo, `CLAUDE_PROJECT_DIR` e `hookSpecificOutput.additionalContext` do
//! `SessionStart`.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use cba_core::analise::{Analise, Cliente, ErroModelo, EstadoSessao};
use cba_core::analises::Analises;
use cba_core::config::Config;
use cba_core::dados::DiretorioDados;
use cba_core::eventos::{DiarioEventos, Mudanca};
use cba_core::tempo;
use cba_kb::{Base, Id, Serie};
use serde_json::{Value, json};

use crate::alteracoes::{self, Retratos, Tarefa};
use crate::preparo::NOME_SERVIDOR;
use crate::protecao;
use crate::sessoes::{Alteracao, RegistroSessao, Sessoes, id_valido};

/// Eventos que o app registra na configuração do cliente (spec, seção 6.2).
///
/// O `PostToolUse` (só da ferramenta `Workflow`, [`matcher_do_evento`]), o
/// `SubagentStart` e o `SubagentStop` acompanham os workflows das análises (spec
/// `docs/specs/2026-11-25-workflows-nas-analises.md`, seções 3.3 e 3.4, #370): não
/// mudam o estado da sessão, só a execução do workflow na análise ([`workflow`],
/// #371).
pub const EVENTOS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "Notification",
    "Stop",
    "SessionEnd",
    "PostToolUse",
    "SubagentStart",
    "SubagentStop",
];

/// `matcher` do grupo de hooks de `evento`: o `PostToolUse` só da ferramenta
/// `Workflow`, para não chamar o app depois de toda ferramenta. Os outros eventos
/// valem para tudo (sem `matcher`).
pub fn matcher_do_evento(evento: &str) -> Option<&'static str> {
    match evento {
        "PostToolUse" => Some("Workflow"),
        _ => None,
    }
}

/// Variável de ambiente com a pasta em que a sessão começou (documentada pelo
/// Claude Code para os comandos de hook).
pub const VAR_DIR_CLAUDE: &str = "CLAUDE_PROJECT_DIR";

/// Tipos de `Notification` em que o cliente espera uma ação do analista.
const NOTIFICACOES_DE_ESPERA: &[&str] = &[
    "permission_prompt",
    "elicitation_dialog",
    "elicitation_url_dialog",
    "agent_needs_input",
];

/// O que o processo do hook devolve ao cliente.
#[derive(Debug, Clone, PartialEq)]
pub struct Resposta {
    /// JSON escrito na saída padrão.
    pub saida: Value,
    /// Código de saída do processo.
    pub codigo: i32,
}

impl Resposta {
    /// `{}` com código 0: o cliente segue normalmente.
    pub fn seguir() -> Self {
        Self {
            saida: Value::Object(Default::default()),
            codigo: 0,
        }
    }

    /// Nega a ferramenta do `PreToolUse` (`permissionDecision: "deny"`), com o
    /// motivo que o agente recebe. O Claude Code decide isso antes de perguntar ao
    /// analista.
    pub fn negar(motivo: &str) -> Self {
        Self {
            saida: json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": motivo,
                }
            }),
            codigo: 0,
        }
    }

    /// Segue normalmente e acrescenta `texto` ao contexto do agente
    /// (`hookSpecificOutput.additionalContext`; vale para `SessionStart` e
    /// `UserPromptSubmit`).
    pub fn com_contexto(evento: &str, texto: &str) -> Self {
        Self {
            saida: json!({
                "hookSpecificOutput": {
                    "hookEventName": evento,
                    "additionalContext": texto,
                }
            }),
            codigo: 0,
        }
    }
}

/// Como o receptor faz o retrato e a conferência do aviso de alteração.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Fundo {
    /// Não faz (testes do receptor que não tratam do aviso).
    #[default]
    Desligado,
    /// Dispara `<executável> fundo <tarefa> <sessao>` e não espera (o normal).
    Processo(PathBuf),
    /// Faz no próprio processo, antes de responder (testes).
    Imediato,
}

/// O que o receptor precisa do processo: o diretório de dados e a pasta do projeto.
#[derive(Debug, Clone, Default)]
pub struct Contexto {
    /// Diretório de dados do app; sem ele, o receptor só responde.
    pub dados: Option<DiretorioDados>,
    /// `CLAUDE_PROJECT_DIR`, quando definido.
    pub diretorio_claude: Option<PathBuf>,
    /// Retrato e conferência do aviso de alteração.
    pub fundo: Fundo,
}

impl Contexto {
    /// Contexto do processo atual (`CBA_DATA_DIR` ou o diretório padrão, e
    /// `CLAUDE_PROJECT_DIR`).
    pub fn do_processo() -> Self {
        Self {
            dados: DiretorioDados::padrao().ok(),
            diretorio_claude: std::env::var_os(VAR_DIR_CLAUDE)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
            fundo: std::env::current_exe()
                .map(Fundo::Processo)
                .unwrap_or_default(),
        }
    }
}

/// Início de uma sessão num projeto cadastrado, para o contexto do `SessionStart`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InicioDeSessao {
    /// Slug do projeto.
    pub projeto: String,
    /// Análise já ligada à sessão (numa retomada).
    pub analise: Option<Id>,
    /// `source` do evento (`startup`, `resume`, `clear`, `compact`, `fork`).
    pub origem: Option<String>,
    /// Texto do `regras-do-projeto.md` da base, como está no arquivo (`None` se não
    /// houver base, projeto na base ou arquivo).
    pub regras: Option<String>,
}

/// Texto que o `SessionStart` acrescenta ao contexto do agente numa sessão de
/// projeto cadastrado: os limites fixos, as regras do projeto e uma nota da sessão
/// (spec, seção 8; detalhes em [`limites`]). Vale para toda origem, inclusive a
/// retomada (`resume`), a compactação (`compact`) e o `/clear`, em que o Claude
/// Code roda o `SessionStart` de novo.
pub fn contexto_inicial(inicio: &InicioDeSessao) -> Option<String> {
    let regras = inicio
        .regras
        .as_deref()
        .and_then(limites::regras_para_o_agente);
    Some(limites::montar(
        &inicio.projeto,
        regras.as_deref(),
        inicio.analise.as_ref(),
        inicio.origem.as_deref(),
    ))
}

/// Por que o `PreToolUse` foi negado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Negacao {
    /// A proteção contra edição está ligada e a ferramenta é de shell.
    Protecao,
    /// O comando de shell executa `cba admin`, que não vale nas sessões de
    /// análise (#493), com ou sem a proteção.
    Admin,
}

/// Como terminou o tratamento de um evento (para o log, sem identificadores).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Desfecho {
    /// Entrada ilegível ou incoerente.
    EntradaInvalida(&'static str),
    /// Evento fora de [`EVENTOS`].
    EventoDesconhecido,
    /// Sem diretório de dados.
    SemDados,
    /// Sem `session_id` utilizável.
    SemSessao,
    /// Sessão fora das pastas dos projetos cadastrados: nada gravado.
    ForaDeProjeto,
    /// Sessão de um projeto; `gravou` diz se o registro mudou e `negar`, se a
    /// ferramenta do `PreToolUse` foi negada, e por quê.
    Sessao {
        inicio: Option<InicioDeSessao>,
        gravou: bool,
        negar: Option<Negacao>,
    },
    /// Falha ao ler ou gravar; a sessão segue assim mesmo.
    Falha(&'static str),
}

impl Desfecho {
    /// Nome curto, para o log.
    pub fn tipo(&self) -> &'static str {
        match self {
            Self::EntradaInvalida(motivo) => motivo,
            Self::EventoDesconhecido => "evento_desconhecido",
            Self::SemDados => "sem_dados",
            Self::SemSessao => "sem_sessao",
            Self::ForaDeProjeto => "fora_de_projeto",
            Self::Sessao {
                negar: Some(Negacao::Protecao),
                ..
            } => "negado_pela_protecao",
            Self::Sessao {
                negar: Some(Negacao::Admin),
                ..
            } => "negado_cba_admin",
            Self::Sessao { gravou: true, .. } => "registrado",
            Self::Sessao { gravou: false, .. } => "sem_mudanca",
            Self::Falha(motivo) => motivo,
        }
    }
}

/// Lê o JSON do evento em `entrada`, atualiza o estado da sessão e decide a
/// resposta.
pub fn tratar(evento: &str, mut entrada: impl Read, contexto: &Contexto) -> Resposta {
    let inicio = Instant::now();
    let mut texto = String::new();
    let desfecho = match entrada.read_to_string(&mut texto) {
        Err(_) => Desfecho::EntradaInvalida("entrada_ilegivel"),
        Ok(_) => match serde_json::from_str::<Value>(&texto) {
            Err(_) => Desfecho::EntradaInvalida("json_invalido"),
            Ok(dados) => receber(evento, &dados, contexto),
        },
    };

    let resposta = match &desfecho {
        Desfecho::Sessao {
            inicio: Some(inicio),
            ..
        } => match contexto_inicial(inicio) {
            Some(texto) => Resposta::com_contexto(evento, &texto),
            None => Resposta::seguir(),
        },
        Desfecho::Sessao {
            negar: Some(Negacao::Protecao),
            ..
        } => Resposta::negar(protecao::MOTIVO),
        Desfecho::Sessao {
            negar: Some(Negacao::Admin),
            ..
        } => Resposta::negar(protecao::MOTIVO_ADMIN),
        _ => Resposta::seguir(),
    };

    let duracao_us = inicio.elapsed().as_micros() as u64;
    let desfecho_tipo = desfecho.tipo();
    match desfecho {
        Desfecho::EntradaInvalida(_) | Desfecho::EventoDesconhecido | Desfecho::Falha(_) => {
            tracing::warn!(evento, duracao_us, desfecho = desfecho_tipo, "hook")
        }
        _ => tracing::info!(evento, duracao_us, desfecho = desfecho_tipo, "hook"),
    }
    resposta
}

/// Atalho para o modo `cba hook`: lê da entrada padrão, com o contexto do processo.
pub fn tratar_stdin(evento: &str) -> Resposta {
    tratar(evento, io::stdin().lock(), &Contexto::do_processo())
}

fn texto_de<'a>(dados: &'a Value, campo: &str) -> Option<&'a str> {
    dados.get(campo).and_then(Value::as_str)
}

/// Estado a que o evento leva a sessão, se algum.
fn destino(evento: &str, dados: &Value) -> Option<EstadoSessao> {
    match evento {
        // O processo abriu (ou voltou, `claude --resume`) e espera a mensagem: o
        // trabalho começa no `UserPromptSubmit` (#222).
        "SessionStart" => Some(EstadoSessao::Concluida),
        "UserPromptSubmit" | "PreToolUse" => Some(EstadoSessao::Ativa),
        "Notification" => match texto_de(dados, "notification_type") {
            None => Some(EstadoSessao::AguardandoAnalista),
            Some(t) if NOTIFICACOES_DE_ESPERA.contains(&t) => {
                Some(EstadoSessao::AguardandoAnalista)
            }
            Some(_) => None,
        },
        // O `Stop` chega logo depois do lançamento de um workflow, que segue em
        // segundo plano: a sessão continua trabalhando (spike da #352, R6).
        "Stop" if workflow::rodando_em_segundo_plano(dados) => Some(EstadoSessao::Ativa),
        "Stop" => Some(EstadoSessao::Concluida),
        "SessionEnd" => Some(EstadoSessao::Encerrada),
        _ => None,
    }
}

/// Ferramentas que escrevem arquivos (diretamente ou por comando): o `PreToolUse`
/// delas espera o retrato do início da sessão.
const FERRAMENTAS_QUE_ESCREVEM: &[&str] = &[
    "Edit",
    "Write",
    "MultiEdit",
    "NotebookEdit",
    "Bash",
    "PowerShell",
];

/// Se `alvo` é a análise de origem da análise a que a sessão `id` já está ligada:
/// as histórias leem a análise de origem (`retomar_analise`) sem passar a trabalhar
/// nela, e religar a sessão levaria o estado dela para a origem (#222). Na dúvida
/// (sem registro, sem a análise ligada), não é.
fn origem_da_ligada(sessoes: &Sessoes, id: &str, alvo: &Id, dados: &DiretorioDados) -> bool {
    let Ok(Some(registro)) = sessoes.obter(id) else {
        return false;
    };
    let Some(ligada) = registro.analise.filter(|a| a != alvo) else {
        return false;
    };
    analises_do_projeto(dados, &registro.projeto)
        .ok()
        .and_then(|analises| analises.carregar(&ligada).ok())
        .is_some_and(|a| a.origem.as_ref() == Some(alvo))
}

/// Análise citada por uma ferramenta do servidor `cba` no `PreToolUse`.
fn analise_da_ferramenta(dados: &Value) -> Option<Id> {
    let ferramenta = texto_de(dados, "tool_name")?;
    ferramenta
        .strip_prefix("mcp__")?
        .strip_prefix(NOME_SERVIDOR)?
        .strip_prefix("__")?;
    let id = Id::analisar(dados.get("tool_input")?.get("analise")?.as_str()?).ok()?;
    (id.serie() == &Serie::Analise).then_some(id)
}

fn receber(evento: &str, dados: &Value, contexto: &Contexto) -> Desfecho {
    if !EVENTOS.contains(&evento) {
        return Desfecho::EventoDesconhecido;
    }
    // O cliente repete o nome do evento no JSON; divergência indica configuração
    // errada, e é melhor não mexer no estado.
    if texto_de(dados, "hook_event_name").is_some_and(|n| n != evento) {
        return Desfecho::EntradaInvalida("evento_divergente");
    }
    let Some(dados_app) = &contexto.dados else {
        return Desfecho::SemDados;
    };
    let Some(id) = texto_de(dados, "session_id").filter(|id| id_valido(id)) else {
        return Desfecho::SemSessao;
    };
    let cwd = texto_de(dados, "cwd").map(PathBuf::from);
    let sessoes = Sessoes::do_diretorio(dados_app);

    // Caminho rápido: sessão já conhecida não precisa do cadastro.
    let projeto = match sessoes.obter(id) {
        Err(_) => return Desfecho::Falha("sessoes_ilegiveis"),
        Ok(Some(r)) => r.projeto,
        Ok(None) => {
            let candidatos = cwd.iter().chain(contexto.diretorio_claude.iter());
            match projeto_de(candidatos, dados_app) {
                Ok(Some(s)) => s,
                Ok(None) => return Desfecho::ForaDeProjeto,
                Err(motivo) => return Desfecho::Falha(motivo),
            }
        }
    };

    let agora = tempo::agora_ms();
    let destino = destino(evento, dados);
    let ligar = (evento == "PreToolUse")
        .then(|| analise_da_ferramenta(dados))
        .flatten()
        .filter(|a| !origem_da_ligada(&sessoes, id, a, dados_app));
    let origem = (evento == "SessionStart")
        .then(|| texto_de(dados, "source").map(str::to_owned))
        .flatten();
    let motivo_fim = (evento == "SessionEnd")
        .then(|| texto_de(dados, "reason").map(str::to_owned))
        .flatten();
    let diretorio = contexto.diretorio_claude.clone().or(cwd);
    let do_workflow = workflow::evento(evento, dados);
    let pasta_do_workflow = match &do_workflow {
        Some(workflow::Evento::Lancado(l)) => l.transcricao.clone(),
        _ => None,
    };

    let resultado = sessoes.alterar_com(
        id,
        |anterior| {
            let mut r = anterior.clone().unwrap_or_else(|| {
                let mut r = RegistroSessao::novo(id, &projeto, agora);
                r.diretorio = diretorio;
                r
            });
            if origem.is_some() {
                r.origem = origem;
            }
            if let Some(d) = destino
                && r.mudar_estado(d, evento == "SessionStart", agora)
                && d == EstadoSessao::Encerrada
            {
                r.motivo_fim = motivo_fim;
            }
            if let Some(a) = ligar {
                r.analise = Some(a);
            }
            if pasta_do_workflow.is_some() {
                r.workflow = pasta_do_workflow;
            }
            let mudou = anterior.as_ref() != Some(&r);
            mudou.then(|| {
                r.atualizada_ms = agora;
                r
            })
        },
        |alteracao| levar_para_analises(alteracao, dados_app),
    );
    match resultado {
        Err(_) => Desfecho::Falha("gravacao_da_sessao"),
        Ok((alteracao, ())) => {
            let atual = alteracao.novo.as_ref().or(alteracao.anterior.as_ref());
            let inicio = (evento == "SessionStart").then(|| InicioDeSessao {
                projeto: projeto.clone(),
                analise: atual.and_then(|r| r.analise.clone()),
                origem: atual.and_then(|r| r.origem.clone()),
                regras: regras_do_projeto(dados_app, &projeto),
            });
            let shell = evento == "PreToolUse"
                && texto_de(dados, "tool_name")
                    .is_some_and(|t| protecao::FERRAMENTAS_NEGADAS_PELO_HOOK.contains(&t));
            let negar = if !shell {
                None
            } else if dados
                .get("tool_input")
                .and_then(|i| texto_de(i, "command"))
                .is_some_and(protecao::executa_cba_admin)
            {
                Some(Negacao::Admin)
            } else if protecao::protegido(dados_app, &projeto) {
                Some(Negacao::Protecao)
            } else {
                None
            };
            if negar.is_none() {
                acompanhar_alteracoes(evento, dados, id, dados_app, &contexto.fundo);
            }
            if let (Some(ev), Some(r)) = (&do_workflow, atual) {
                acompanhar_workflow(ev, r, dados_app, agora);
            }
            Desfecho::Sessao {
                inicio,
                gravou: alteracao.mudou(),
                negar,
            }
        }
    }
}

/// Leva o evento do workflow à análise ligada à sessão (#371). Só lê o
/// `journal.jsonl` quando o evento é de um agente ou do fim, e só grava quando a
/// execução muda. Falhas só vão para o log.
fn acompanhar_workflow(
    evento: &workflow::Evento,
    registro: &RegistroSessao,
    dados: &DiretorioDados,
    agora: u64,
) {
    let Some(id) = &registro.analise else {
        return;
    };
    let journal = match evento {
        workflow::Evento::AgenteTerminou {
            transcricao: Some(pasta),
        } => workflow::fases_do_journal(pasta),
        workflow::Evento::AgenteIniciou
        | workflow::Evento::AgenteTerminou { .. }
        | workflow::Evento::Fim(_) => registro
            .workflow
            .as_deref()
            .and_then(workflow::fases_do_journal),
        _ => None,
    };
    let analises = match analises_do_projeto(dados, &registro.projeto) {
        Ok(a) => a,
        Err(motivo) => {
            tracing::warn!(motivo, "workflow não levado à análise");
            return;
        }
    };
    // Lê antes, sem trava, para não gravar (nem notificar o app) sem mudança.
    let mut teste = match analises.carregar(id) {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!(
                erro = cba_core::analises::tipo_do_erro(&e),
                "workflow não levado à análise"
            );
            return;
        }
    };
    if !workflow::aplicar(&mut teste, evento, &registro.id, agora, journal.clone()) {
        return;
    }
    alterar_analise(&analises, id, |a, _| {
        workflow::aplicar(a, evento, &registro.id, agora, journal);
        Ok(())
    });
}

/// Retrato e conferência do aviso de alteração (veja o início do módulo). Falhas
/// só vão para o log.
fn acompanhar_alteracoes(
    evento: &str,
    dados: &Value,
    id: &str,
    dados_app: &DiretorioDados,
    fundo: &Fundo,
) {
    if *fundo == Fundo::Desligado {
        return;
    }
    let retratos = Retratos::do_diretorio(dados_app);
    let mut tarefa = None;
    if !retratos.reservado(id) {
        match retratos.reservar(id) {
            Ok(true) => tarefa = Some(Tarefa::Retratar),
            Ok(false) => {}
            Err(_) => tracing::warn!("retrato da sessão não reservado"),
        }
    }
    match evento {
        "Stop" | "SessionEnd" if tarefa.is_none() => tarefa = Some(Tarefa::Conferir),
        "PreToolUse"
            if texto_de(dados, "tool_name")
                .is_some_and(|t| FERRAMENTAS_QUE_ESCREVEM.contains(&t)) =>
        {
            // Depois de disparar o retrato (se for o caso), espera por ele.
            if let Some(t) = tarefa.take() {
                rodar_tarefa(t, id, dados_app, fundo);
            }
            if !retratos.aguardar(id, alteracoes::ESPERA_DO_RETRATO) {
                tracing::warn!("retrato da sessão não ficou pronto a tempo");
            }
        }
        _ => {}
    }
    if let Some(t) = tarefa {
        rodar_tarefa(t, id, dados_app, fundo);
    }
}

fn rodar_tarefa(tarefa: Tarefa, id: &str, dados_app: &DiretorioDados, fundo: &Fundo) {
    let resultado = match fundo {
        Fundo::Desligado => return,
        Fundo::Processo(exe) => {
            alteracoes::disparar(exe, tarefa, id).map_err(|e| format!("{:?}", e.kind()))
        }
        Fundo::Imediato => alteracoes::executar(dados_app, tarefa, id)
            .map_err(|e| alteracoes::tipo_do_erro(&e).to_owned()),
    };
    if let Err(erro) = resultado {
        tracing::warn!(
            tarefa = tarefa.nome(),
            erro,
            "tarefa do aviso de alteração falhou"
        );
    }
}

/// Projeto cadastrado da primeira pasta de `pastas` que pertence a algum.
fn projeto_de<'a>(
    pastas: impl Iterator<Item = &'a PathBuf>,
    dados: &DiretorioDados,
) -> Result<Option<String>, &'static str> {
    let mut projetos = None;
    for pasta in pastas {
        // O cadastro só é lido se houver uma pasta para conferir, e uma vez só.
        if projetos.is_none() {
            let lista = cba_index::Cadastro::em(dados.projetos())
                .listar()
                .map_err(|_| "cadastro_ilegivel")?;
            if lista.is_empty() {
                return Ok(None);
            }
            projetos = Some(lista);
        }
        if let Some(s) = projeto_da_pasta(pasta, projetos.as_deref().unwrap_or_default()) {
            return Ok(Some(s));
        }
    }
    Ok(None)
}

/// Projeto cadastrado que contém `pasta`, vencendo a pasta cadastrada mais
/// específica. Numa worktree do git, vale o caminho correspondente no repositório
/// principal. Não lê o escopo nem as exclusões dos projetos: só os caminhos.
pub fn projeto_da_pasta(pasta: &Path, projetos: &[cba_index::Projeto]) -> Option<String> {
    let pasta = dunce::canonicalize(pasta).ok()?;
    if let Some(s) = mais_especifico(&pasta, projetos) {
        return Some(s);
    }
    let git = cba_index::detectar_git(&pasta)?;
    if !git.worktree {
        return None;
    }
    let relativo = pasta.strip_prefix(&git.raiz).ok()?;
    mais_especifico(&git.raiz_principal.join(relativo), projetos)
}

fn mais_especifico(pasta: &Path, projetos: &[cba_index::Projeto]) -> Option<String> {
    projetos
        .iter()
        .flat_map(|s| s.pastas.iter().map(move |p| (s, &p.caminho)))
        .filter(|(_, caminho)| pasta.starts_with(caminho))
        .max_by_key(|(_, caminho)| caminho.components().count())
        .map(|(s, _)| s.id.clone())
}

/// Leva a mudança do registro para as análises: a sessão entra na análise ligada
/// (ou muda de estado nela) e sai como concluída de uma análise anterior. Falhas só
/// vão para o log: o registro da sessão já está gravado.
fn levar_para_analises(alteracao: &Alteracao, dados: &DiretorioDados) {
    let Some(novo) = &alteracao.novo else {
        return;
    };
    let anterior = alteracao.anterior.as_ref();
    let analise_anterior = anterior.and_then(|r| r.analise.as_ref());
    let mudou_estado = anterior.is_none_or(|r| r.estado != novo.estado);
    let religou = analise_anterior != novo.analise.as_ref();
    let Some(analise) = &novo.analise else {
        return;
    };
    if !mudou_estado && !religou {
        return;
    }
    let analises = match analises_do_projeto(dados, &novo.projeto) {
        Ok(a) => a,
        Err(motivo) => {
            tracing::warn!(motivo, "estado da sessão não levado à análise");
            return;
        }
    };
    if religou && let Some(antiga) = analise_anterior {
        alterar_analise(&analises, antiga, |a, agora| {
            if a.sessoes.iter().any(|s| s.id == novo.id) {
                a.atualizar_sessao(&novo.id, EstadoSessao::Concluida, agora)
            } else {
                Ok(())
            }
        });
    }
    alterar_analise(&analises, analise, |a, agora| {
        sincronizar(a, &novo.id, novo.cliente, novo.estado, agora)
    });
}

fn alterar_analise(
    analises: &Analises,
    id: &Id,
    alterar: impl FnOnce(&mut Analise, u64) -> Result<(), ErroModelo>,
) {
    if let Err(e) = analises.alterar(id, Mudanca::Sessao, alterar) {
        tracing::warn!(
            erro = cba_core::analises::tipo_do_erro(&e),
            "estado da sessão não levado à análise"
        );
    }
}

/// Põe a sessão `id` no estado `destino` dentro da análise, ligando-a se ainda não
/// estiver (ou reabrindo-a, se estava encerrada).
pub fn sincronizar(
    analise: &mut Analise,
    id: &str,
    cliente: Cliente,
    destino: EstadoSessao,
    agora_ms: u64,
) -> Result<(), ErroModelo> {
    let atual = analise
        .sessoes
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.estado);
    match atual {
        Some(e) if e == destino => Ok(()),
        Some(e) if e != EstadoSessao::Encerrada || destino == EstadoSessao::Encerrada => {
            analise.atualizar_sessao(id, destino, agora_ms)
        }
        // Ausente ou encerrada voltando: liga (ou reabre) e então muda.
        _ => {
            analise.iniciar_sessao(id, cliente, agora_ms)?;
            if destino == EstadoSessao::Ativa {
                Ok(())
            } else {
                analise.atualizar_sessao(id, destino, agora_ms)
            }
        }
    }
}

/// Texto do `regras-do-projeto.md` do projeto na base configurada. Falhas só vão
/// para o log (sem caminhos): os limites seguem para a sessão sem as regras.
fn regras_do_projeto(dados: &DiretorioDados, projeto: &str) -> Option<String> {
    let ler = || -> Result<Option<String>, &'static str> {
        let config = Config::ler(dados).map_err(|_| "config_ilegivel")?;
        let raiz = config.base().ok_or("base_nao_configurada")?;
        let base = Base::abrir(raiz).map_err(|_| "base_inacessivel")?;
        let kb = base.projeto(projeto).map_err(|_| "projeto_fora_da_base")?;
        kb.ler_regras_do_projeto().map_err(|_| "regras_ilegiveis")
    };
    match ler() {
        Ok(regras) => regras,
        Err(motivo) => {
            tracing::info!(motivo, "sessão sem as regras do projeto");
            None
        }
    }
}

/// Análises do projeto na base configurada, sem montar o ambiente inteiro (sem
/// escopo nem exclusões, e sem criar nada na base).
fn analises_do_projeto(dados: &DiretorioDados, projeto: &str) -> Result<Analises, &'static str> {
    let config = Config::ler(dados).map_err(|_| "config_ilegivel")?;
    let raiz = config.base().ok_or("base_nao_configurada")?;
    let base = Base::abrir(raiz).map_err(|_| "base_inacessivel")?;
    let kb = base.projeto(projeto).map_err(|_| "projeto_fora_da_base")?;
    Ok(Analises::new(
        kb,
        Arc::new(DiarioEventos::do_diretorio(dados)),
    ))
}

pub mod limites;
pub mod workflow;

#[cfg(test)]
mod tests;
