//! Grupo `projeto` do `cba admin` (#495): o cadastro dos projetos que as telas
//! do primeiro uso e de Configurações › Projetos fazem.
//!
//! As ações chamam as mesmas funções que os comandos Tauri chamam: prévia e
//! cadastro ([`crate::primeiro_uso`]), leitura, entregáveis, desfazer e
//! descadastrar ([`crate::configuracoes`]), repositórios e prontidão
//! ([`crate::repositorios`]), preparo do ambiente ([`crate::analise`]),
//! proteção ([`crate::alteracoes`]), mapa ([`crate::projeto`]) e a Saúde do
//! cadastro ([`crate::saude`]). Aqui ficam só a leitura dos argumentos, a
//! checagem prévia que decide o código de saída e a saída em texto e JSON.

use std::path::{Path, PathBuf};

use cba_core::dados::DiretorioDados;
use cba_core::eventos::Mudanca;
use cba_docs::entregaveis;
use cba_index::{Destino, Metodologia, TipoHabilitado};
use cba_repos::demanda::Ferramentas;
use cba_repos::prontidao::{Prontidao, Situacao};
use cba_repos::providers::Conexao;
use cba_repos::{
    DestinoDocs, GithubConfig, GitlabConfig, JiraConfig, RepositorioCodigo, Repositorios,
    TrackerConfig, TrackerKind,
};
use cba_session::preparo::Preparador;
use serde::Serialize;
use serde_json::{Value, json};

use super::registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo, Opcao};
use super::saida::{ErroAdmin, Resultado, Saida};
use crate::configuracoes::{self, AjusteLeitura, ProjetoConfig};
use crate::primeiro_uso::{self, PedidoProjeto, PreviaProjeto, ResumoInventario};
use crate::saude::{self, EstadoItem, ItemSaude};
use crate::{alteracoes, analise, conexoes, projeto, repositorios};

const ID: Argumento = Argumento {
    nome: "id",
    descricao: "identificador do projeto (veja cba admin projeto listar)",
    obrigatorio: true,
};

const fn lista(nome: &'static str, valor: &'static str, descricao: &'static str) -> Opcao {
    Opcao {
        nome,
        valor: Some(valor),
        obrigatoria: false,
        repetivel: true,
        descricao,
    }
}

const PASTA: Opcao = Opcao {
    nome: "pasta",
    valor: Some("CAMINHO"),
    obrigatoria: true,
    repetivel: true,
    descricao: "caminho completo de uma pasta do código; pode repetir (a primeira é a raiz)",
};
const EXCLUSAO: Opcao = lista(
    "exclusao",
    "PADRAO",
    "padrão a excluir da análise, além dos padrão (segredos, dependências, binários); pode repetir",
);
const INCLUSAO: Opcao = lista(
    "inclusao",
    "PADRAO",
    "padrão excluído por padrão que volta para a análise; pode repetir",
);
const CONEXAO: Opcao = Opcao::valor(
    "conexao",
    "ID",
    false,
    "conexão de onde vêm o tipo, o host e a credencial (veja cba admin conexao listar)",
);
const URL: Opcao = Opcao::valor(
    "url",
    "URL",
    false,
    "URL de clone do repositório (HTTPS ou SSH); dela saem o host e o caminho",
);
const CAMINHO: Opcao = Opcao::valor(
    "caminho",
    "CAMINHO",
    false,
    "caminho do repositório no host (dono/repo, grupo/sub/app), sem a URL",
);
const BRANCH: Opcao = Opcao::valor("branch", "BRANCH", false, "branch; vazio = a padrão");

const RETORNO_PROJETO: &str = "lista de projetos como as configurações mostram: id, nome, pastas \
    [{caminho, prefixo, existe}], exclusoes, inclusoes, repositorios {codigo, tracker, docs}, \
    ambienteTeste, mascararDemanda, atualizarCodigo";
const RETORNO_PREVIA: &str = "a prévia da tela: id, nome, pastas, exclusoes, inclusoes, \
    inclusoesVistas, jaCadastrado e inventario {analisados, bytesAnalisados, ignorados, \
    porLinguagem, porMotivo, gruposIgnorados, itensIgnorados...}";

const LISTAR: Acao = Acao {
    nome: "listar",
    descricao: "Lista os projetos cadastrados: pastas, repositórios e demandas.",
    retorno: RETORNO_PROJETO,
    argumentos: &[],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: listar,
};

const MOSTRAR: Acao = Acao {
    nome: "mostrar",
    descricao: "Mostra um projeto: pastas, repositórios, rastreador, destino da documentação, \
                entregáveis e o estado do ambiente do Claude (com a proteção).",
    retorno: "projeto (como cada item de listar), entregaveis {metodologia, tipos, padrao}, \
              entregaveisConfigurados, ambiente {pronto, pendencias, verificacao} ou null, \
              protecao {ligada, completa, regras...} ou null",
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: mostrar,
};

const CADASTRAR: Acao = Acao {
    nome: "cadastrar",
    descricao: "Cadastra um projeto: inventaria as pastas e cria o projeto na base (a base \
                precisa estar escolhida). Com --simular, mostra a prévia do inventário da tela \
                de cadastro sem gravar nada.",
    retorno: RETORNO_PREVIA,
    argumentos: &[],
    opcoes: &[
        Opcao::valor("nome", "NOME", true, "nome do projeto; o id sai dele"),
        PASTA,
        EXCLUSAO,
        INCLUSAO,
    ],
    destrutiva: false,
    simulavel: true,
    credencial: Credencial::Nenhuma,
    executar: cadastrar,
};

const EDITAR: Acao = Acao {
    nome: "editar",
    descricao: "Ajusta o que é analisado (pastas, exclusões e reinclusões; cada lista passada \
                substitui a atual, e --exclusao= vazia limpa) e as opções do projeto. Com \
                --simular, mostra a prévia do inventário sem gravar.",
    retorno: "com --pasta, --exclusao ou --inclusao: o inventário refeito (ou a prévia), como \
              em cadastrar; e projeto (como em mostrar)",
    argumentos: &[ID],
    opcoes: &[
        Opcao {
            obrigatoria: false,
            ..PASTA
        },
        EXCLUSAO,
        INCLUSAO,
        Opcao::valor(
            "mascarar-demanda",
            "sim|nao",
            false,
            "mascara os dados pessoais do texto da demanda ao exportar e publicar",
        ),
        Opcao::valor(
            "atualizar-codigo",
            "sim|nao",
            false,
            "atualiza o código ao iniciar a sessão de uma análise nova",
        ),
    ],
    destrutiva: false,
    simulavel: true,
    credencial: Credencial::Nenhuma,
    executar: editar,
};

const REPOSITORIOS: Acao = Acao {
    nome: "repositorios",
    descricao: "Repositórios de código do projeto. definir: acrescenta um repositório ou \
                atualiza o de mesmo host e caminho (--conexao, --pasta, e --url ou --caminho; \
                sem os dois, saem do remoto git da pasta). detectar: os repositórios git nas \
                pastas do projeto (ou em --pasta). prontidao: confere código, demandas e \
                documentação passo a passo (código 5 se algum passo falhar). Um repositório \
                cadastrado não sai.",
    retorno: "definir: repositorios {codigo, tracker, docs}; detectar: lista {caminho, branch, \
              remoto, forja, host, caminhoRepo}; prontidao: integracoes [{titulo, passos [{id, \
              rotulo, situacao, detalhe, orientacao}]}]",
    argumentos: &[
        ID,
        Argumento {
            nome: "operacao",
            descricao: "definir, detectar ou prontidao",
            obrigatorio: true,
        },
    ],
    opcoes: &[
        CONEXAO,
        Opcao::valor(
            "pasta",
            "CAMINHO",
            false,
            "definir: a pasta local do repositório; detectar: onde procurar",
        ),
        URL,
        CAMINHO,
        BRANCH,
    ],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: repositorios_acao,
};

const RASTREADOR: Acao = Acao {
    nome: "rastreador",
    descricao: "Define de onde vêm as demandas: a conexão (GitHub, GitLab ou Jira) e a chave \
                (dono/repo no GitHub, grupo/projeto no GitLab, a chave do projeto no Jira). No \
                Jira, sem --jql, só a sprint ativa. O tipo não muda depois de cadastrado.",
    retorno: "repositorios {codigo, tracker, docs}",
    argumentos: &[ID],
    opcoes: &[
        Opcao {
            obrigatoria: true,
            ..CONEXAO
        },
        Opcao::valor(
            "chave",
            "CHAVE",
            false,
            "dono/repo (GitHub), grupo/projeto (GitLab) ou a chave do projeto (Jira, como FAT); \
             obrigatória no primeiro cadastro",
        ),
        Opcao::valor(
            "jql",
            "JQL",
            false,
            "Jira: filtro das issues, no lugar da sprint ativa",
        ),
        Opcao::sinal(
            "sprint-ativa",
            "Jira: só as issues da sprint ativa (o padrão)",
        ),
        Opcao::valor(
            "max-issues",
            "N",
            false,
            "Jira com --jql: limite de issues (1 a 5000; padrão 100)",
        ),
    ],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: rastreador,
};

const DOCS: Acao = Acao {
    nome: "docs",
    descricao: "Define onde a documentação é publicada: um repositório só dela (--conexao e \
                --url ou --caminho, com --pasta do clone e --branch base) ou uma subpasta de um \
                repositório de código do projeto (--codigo host/caminho --subpasta docs/negocio). \
                --remover tira o destino.",
    retorno: "repositorios {codigo, tracker, docs}",
    argumentos: &[ID],
    opcoes: &[
        CONEXAO,
        URL,
        CAMINHO,
        Opcao::valor(
            "pasta",
            "CAMINHO",
            false,
            "pasta local do clone do repositório da documentação",
        ),
        Opcao::valor(
            "branch",
            "BRANCH",
            false,
            "branch base do PR/MR; vazio = a padrão",
        ),
        Opcao::valor(
            "subpasta",
            "SUBPASTA",
            false,
            "subpasta dentro do repositório (docs/negocio); vazia = a raiz",
        ),
        Opcao::valor(
            "codigo",
            "HOST/CAMINHO",
            false,
            "repositório de código do projeto que recebe a documentação numa subpasta",
        ),
        Opcao::sinal("remover", "tira o destino da documentação"),
    ],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: docs,
};

const ENTREGAVEIS: Acao = Acao {
    nome: "entregaveis",
    descricao: "Mostra ou ajusta os entregáveis do projeto. --metodologia aplica a predefinição \
                (agil ou rup); ligar, desligar ou trocar um tipo à mão passa para personalizado. \
                Sem opções, só mostra.",
    retorno: "entregaveis {metodologia, tipos [{tipo, template, destino}], padrao}, \
              configurada; sem opções, também catalogo, predefinicoes e templatesDaBase",
    argumentos: &[ID],
    opcoes: &[
        Opcao::valor(
            "metodologia",
            "METODOLOGIA",
            false,
            "agil, rup ou personalizado",
        ),
        lista("ligar", "TIPO", "habilita o tipo do catálogo; pode repetir"),
        lista("desligar", "TIPO", "desabilita o tipo; pode repetir"),
        Opcao::valor(
            "padrao",
            "TIPO",
            false,
            "tipo oferecido primeiro (um dos habilitados)",
        ),
        lista(
            "template",
            "TIPO=ARQUIVO",
            "template de _templates/ na base para o tipo; TIPO= (vazio) volta ao padrão",
        ),
        lista(
            "destino",
            "TIPO=DESTINO",
            "destino do tipo: exportar, repositorio_docs ou comentario_rastreador",
        ),
    ],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: entregaveis_acao,
};

const AMBIENTE: Acao = Acao {
    nome: "ambiente",
    descricao: "Ambiente do Claude do projeto (servidor MCP, hooks e proteção). verificar: o \
                que falta. preparar: grava o servidor MCP e os hooks e, com --proteger, liga a \
                proteção contra edição, como a tela de preparo; com --simular, só o plano. \
                desfazer (exige --confirmar): desliga a proteção e tira o servidor MCP e, no \
                último projeto, os hooks.",
    retorno: "verificar: ambiente {pronto, pendencias, verificacao}, protecao; preparar: preparo \
              {diretorio, chave, alteracoes, backups, gravado}, protecao (com --proteger); \
              desfazer: protecaoTirada, preparo, avisos, igualAoAntes",
    argumentos: &[
        ID,
        Argumento {
            nome: "operacao",
            descricao: "preparar, desfazer ou verificar",
            obrigatorio: true,
        },
    ],
    opcoes: &[Opcao::sinal(
        "proteger",
        "preparar: liga também a proteção contra edição",
    )],
    destrutiva: true,
    simulavel: true,
    credencial: Credencial::Nenhuma,
    executar: ambiente,
};

const SAUDE: Acao = Acao {
    nome: "saude",
    descricao: "O checklist da tela \"Saúde do cadastro\": código, demandas, destino da \
                documentação, o que é analisado e o agente, cada item com a orientação em \
                comando. Confere as integrações na rede, como a tela ao abrir. Sai com 0 mesmo \
                com pendências: veja pendencias e verde.",
    retorno: "projeto, verde (todos os itens ok), pendencias (itens com problema), itens [{id, \
              estado (ok, problema ou neutro), titulo, texto, acao, aba, acessos, orientacao}] e \
              erros (o que não pôde ser conferido)",
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: saude_acao,
};

const MAPEAR: Acao = Acao {
    nome: "mapear",
    descricao: "Gera de novo o mapa estrutural do projeto (pastas, linguagens, símbolos e \
                dependências).",
    retorno: "geradoEm e modulo {caminho, arquivos, falhas, linguagens, simbolos, subpastas, \
              dependencias}",
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: false,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: mapear,
};

const DESCADASTRAR: Acao = Acao {
    nome: "descadastrar",
    descricao: "Desfaz o ambiente do Claude (proteção, servidor MCP e hooks) e só então apaga \
                o cadastro, o inventário e o mapa. Os documentos na base ficam.",
    retorno: "ambiente (como em ambiente desfazer) e documentos (a pasta do projeto na base, que \
              fica)",
    argumentos: &[ID],
    opcoes: &[],
    destrutiva: true,
    simulavel: false,
    credencial: Credencial::Nenhuma,
    executar: descadastrar,
};

pub const GRUPO: Grupo = Grupo {
    nome: "projeto",
    descricao: "projetos cadastrados: pastas, repositórios, demandas, entregáveis e o ambiente \
                do Claude",
    acoes: &[
        LISTAR,
        MOSTRAR,
        CADASTRAR,
        EDITAR,
        REPOSITORIOS,
        RASTREADOR,
        DOCS,
        ENTREGAVEIS,
        AMBIENTE,
        SAUDE,
        MAPEAR,
        DESCADASTRAR,
    ],
};

// ---------------------------------------------------------------- recursos

/// O que as ações usam além do diretório de dados: a configuração do Claude
/// Code (para o ambiente) e as ferramentas externas (para a prontidão). Os
/// testes trocam os dois.
pub(super) struct Recursos {
    pub preparador: Result<Preparador, String>,
    pub ferramentas: Ferramentas,
}

impl Recursos {
    /// Os do processo. Aponta também o catálogo de conexões do processo para o
    /// arquivo de conexões, como a janela e o servidor MCP fazem ao abrir: a
    /// prontidão de um repositório com conexão a procura nele.
    fn do_processo(dados: &DiretorioDados) -> Self {
        if let Err(e) = conexoes::carregar(dados) {
            tracing::warn!(erro = %e, "catálogo de conexões não carregado");
        }
        let preparador = std::env::current_exe()
            .map_err(|e| format!("caminho do executável do app: {e}"))
            .and_then(|exe| Preparador::padrao(exe).map_err(|e| e.to_string()));
        Recursos {
            preparador,
            ferramentas: Ferramentas::default(),
        }
    }

    fn preparador(&self) -> Result<&Preparador, ErroAdmin> {
        self.preparador.as_ref().map_err(|e| {
            ErroAdmin::falha_externa(format!(
                "a configuração do Claude Code não foi encontrada: {e}"
            ))
        })
    }
}

// ---------------------------------------------------------------- ações

fn listar(ctx: &Contexto, _: &Entrada) -> Resultado {
    listar_projetos(&ctx.dados)
}

fn mostrar(ctx: &Contexto, e: &Entrada) -> Resultado {
    mostrar_projeto(&ctx.dados, &Recursos::do_processo(&ctx.dados), id_do(e)?)
}

fn cadastrar(ctx: &Contexto, e: &Entrada) -> Resultado {
    let pedido = PedidoProjeto {
        nome: e.valor("nome").unwrap_or_default().trim().to_string(),
        pastas: e.valores("pasta").to_vec(),
        exclusoes: e.valores("exclusao").to_vec(),
        inclusoes: e.valores("inclusao").to_vec(),
        repositorios: Repositorios::default(),
    };
    cadastrar_projeto(&ctx.dados, &pedido, e.simular())
}

fn editar(ctx: &Contexto, e: &Entrada) -> Resultado {
    editar_projeto(&ctx.dados, id_do(e)?, e)
}

fn repositorios_acao(ctx: &Contexto, e: &Entrada) -> Resultado {
    repositorios_do_projeto(&ctx.dados, &Recursos::do_processo(&ctx.dados), id_do(e)?, e)
}

fn rastreador(ctx: &Contexto, e: &Entrada) -> Resultado {
    definir_rastreador(&ctx.dados, id_do(e)?, e)
}

fn docs(ctx: &Contexto, e: &Entrada) -> Resultado {
    definir_docs(&ctx.dados, id_do(e)?, e)
}

fn entregaveis_acao(ctx: &Contexto, e: &Entrada) -> Resultado {
    ajustar_entregaveis(&ctx.dados, id_do(e)?, e)
}

fn ambiente(ctx: &Contexto, e: &Entrada) -> Resultado {
    ambiente_do_projeto(&ctx.dados, &Recursos::do_processo(&ctx.dados), id_do(e)?, e)
}

fn saude_acao(ctx: &Contexto, e: &Entrada) -> Resultado {
    saude_do_projeto(&ctx.dados, &Recursos::do_processo(&ctx.dados), id_do(e)?)
}

fn mapear(ctx: &Contexto, e: &Entrada) -> Resultado {
    mapear_projeto(&ctx.dados, id_do(e)?)
}

fn descadastrar(ctx: &Contexto, e: &Entrada) -> Resultado {
    descadastrar_projeto(&ctx.dados, &Recursos::do_processo(&ctx.dados), id_do(e)?, e)
}

fn id_do(e: &Entrada) -> Result<&str, ErroAdmin> {
    e.argumento("id")
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| ErroAdmin::uso("falta o argumento <id>"))
}

// ------------------------------------------------------------ apoio

/// Erro de uma função comum (texto), no código certo. As checagens que decidem
/// o código já rodaram antes quando dava; o que sobra é classificado pelo texto.
fn da_funcao(msg: String) -> ErroAdmin {
    if msg.contains("não está cadastrad") {
        ErroAdmin::nao_encontrado(msg)
    } else if msg.contains("inacessível")
        || msg.contains("ilegível")
        || msg.contains("não foram gravad")
    {
        ErroAdmin::falha_externa(msg)
    } else {
        ErroAdmin::validacao(msg)
    }
}

/// O projeto cadastrado, ou o erro com a orientação (código 3).
fn exigir(dados: &DiretorioDados, id: &str) -> Result<ProjetoConfig, ErroAdmin> {
    configuracoes::projeto_config(dados, id).map_err(|e| {
        if e.contains("não está cadastrado") {
            ErroAdmin::nao_encontrado(format!(
                "o projeto \"{id}\" não está cadastrado. Veja: cba admin projeto listar"
            ))
        } else {
            ErroAdmin::falha_externa(format!("cadastro do projeto \"{id}\" ilegível: {e}"))
        }
    })
}

/// A conexão cadastrada, ou o erro com a orientação (código 3).
fn exigir_conexao(dados: &DiretorioDados, id: &str) -> Result<Conexao, ErroAdmin> {
    conexoes::conexoes(dados)
        .map_err(ErroAdmin::falha_externa)?
        .into_iter()
        .find(|c| c.id == id.trim())
        .ok_or_else(|| {
            ErroAdmin::nao_encontrado(format!(
                "a conexão \"{}\" não está cadastrada. Veja: cba admin conexao listar",
                id.trim()
            ))
        })
}

fn sim_ou_nao(e: &Entrada, nome: &str) -> Result<Option<bool>, ErroAdmin> {
    match e.valor(nome).map(|v| v.trim().to_lowercase()) {
        None => Ok(None),
        Some(v) if v == "sim" => Ok(Some(true)),
        Some(v) if v == "nao" || v == "não" => Ok(Some(false)),
        Some(v) => Err(ErroAdmin::uso(format!(
            "--{nome} espera sim ou nao, recebeu \"{v}\""
        ))),
    }
}

fn plural(n: usize, um: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { varios })
}

/// “2 pastas · 1 repositório de código · demandas do Jira FAT”, como a tela.
fn resumo(p: &ProjetoConfig) -> String {
    let demandas = p.repositorios.tracker.as_ref().map_or_else(
        || "sem demandas conectadas".to_string(),
        |t| format!("demandas do {}", saude::descrever_demandas(t)),
    );
    format!(
        "{} · {} · {demandas}",
        plural(p.pastas.len(), "pasta", "pastas"),
        plural(
            p.repositorios.codigo.len(),
            "repositório de código",
            "repositórios de código"
        )
    )
}

fn descrever_repositorios(r: &Repositorios) -> String {
    let mut linhas = Vec::new();
    if r.codigo.is_empty() {
        linhas.push("Código: nenhum repositório.".to_string());
    }
    for c in &r.codigo {
        linhas.push(format!(
            "Código: {}{}{}{}",
            c.rotulo(),
            c.pasta
                .as_ref()
                .map(|p| format!(" em {}", p.display()))
                .unwrap_or_default(),
            if c.branch.trim().is_empty() {
                String::new()
            } else {
                format!(", branch {}", c.branch.trim())
            },
            if c.conexao.is_empty() {
                String::new()
            } else {
                format!(" (conexão {})", c.conexao)
            }
        ));
    }
    linhas.push(match &r.tracker {
        None => "Demandas: não conectadas.".to_string(),
        Some(t) => {
            let conexao = match t {
                TrackerConfig::Github(g) => &g.conexao,
                TrackerConfig::Gitlab(g) => &g.conexao,
                TrackerConfig::Jira(j) => &j.conexao,
            };
            let filtro = match t.jira() {
                Some(j) if j.active_sprint_only => ", só a sprint ativa".to_string(),
                Some(j) => format!(", JQL {}", j.jql.trim()),
                None => String::new(),
            };
            format!(
                "Demandas: {}{filtro}{}",
                saude::descrever_demandas(t),
                if conexao.is_empty() {
                    String::new()
                } else {
                    format!(" (conexão {conexao})")
                }
            )
        }
    });
    linhas.push(match &r.docs {
        None => "Documentação: sem destino.".to_string(),
        Some(d) => format!("Documentação: {}", saude::descrever_destino(d, &r.codigo)),
    });
    linhas.join("\n")
}

fn descrever_projeto(p: &ProjetoConfig) -> String {
    let mut t = format!("{} ({})\n", p.nome, p.id);
    for pasta in &p.pastas {
        t.push_str(&format!(
            "Pasta: {}{}\n",
            pasta.caminho.display(),
            if pasta.existe {
                ""
            } else {
                " (não existe mais)"
            }
        ));
    }
    if !p.exclusoes.is_empty() {
        t.push_str(&format!("Exclusões: {}\n", p.exclusoes.join(", ")));
    }
    if !p.inclusoes.is_empty() {
        t.push_str(&format!("Reinclusões: {}\n", p.inclusoes.join(", ")));
    }
    t.push_str(&descrever_repositorios(&p.repositorios));
    t
}

fn descrever_inventario(i: &ResumoInventario) -> String {
    let linguagens: Vec<String> = i
        .por_linguagem
        .iter()
        .take(5)
        .map(|c| format!("{} {}", c.rotulo, c.quantidade))
        .collect();
    format!(
        "{} analisados, {} ignorados{}.",
        plural(i.analisados, "arquivo", "arquivos"),
        i.total_itens_ignorados,
        if linguagens.is_empty() {
            String::new()
        } else {
            format!(" ({})", linguagens.join(", "))
        }
    )
}

fn descrever_previa(p: &PreviaProjeto) -> String {
    let mut t = format!("Prévia de \"{}\" ({}): nada foi gravado.\n", p.nome, p.id);
    for pasta in &p.pastas {
        t.push_str(&format!(
            "Pasta: {}{}\n",
            pasta.caminho.display(),
            pasta
                .remoto
                .as_ref()
                .map(|r| format!(" (remoto {r})"))
                .unwrap_or_default()
        ));
    }
    t.push_str(&descrever_inventario(&p.inventario));
    if p.ja_cadastrado {
        t.push_str("\nJá existe um projeto com este id.");
    }
    t
}

fn descrever_prontidao(p: &Prontidao) -> String {
    if p.integracoes.is_empty() {
        return "Nenhuma integração cadastrada: nada a conferir.".to_string();
    }
    let mut t = String::new();
    for i in &p.integracoes {
        t.push_str(&format!(
            "{}: {}\n",
            i.titulo,
            if i.pronta() { "pronta" } else { "com problema" }
        ));
        for passo in &i.passos {
            let marca = match passo.situacao {
                Situacao::Ok => "ok",
                Situacao::Falhou => "falhou",
                Situacao::Pulado => "pulado",
            };
            t.push_str(&format!(
                "  [{marca}] {}{}\n",
                passo.rotulo,
                passo
                    .detalhe
                    .as_deref()
                    .filter(|d| !d.is_empty())
                    .map(|d| format!(": {d}"))
                    .unwrap_or_default()
            ));
            if passo.situacao == Situacao::Falhou
                && let Some(o) = &passo.orientacao
            {
                t.push_str(&format!("    → {o}\n"));
            }
        }
    }
    t
}

fn descrever_alteracoes(p: &cba_session::preparo::Resultado) -> String {
    let mudancas: Vec<String> = p
        .alteracoes
        .iter()
        .filter_map(|a| {
            let acao = serde_json::to_value(a.acao).ok()?;
            let acao = acao.as_str()?.to_string();
            (acao != "sem_mudanca" && acao != "preservado")
                .then(|| format!("  {acao}: {}", a.arquivo.display()))
        })
        .collect();
    if mudancas.is_empty() {
        "  nada a mudar: já está preparado".to_string()
    } else {
        mudancas.join("\n")
    }
}

// ------------------------------------------------------------ a lógica

pub(super) fn listar_projetos(dados: &DiretorioDados) -> Resultado {
    let lista = configuracoes::configuracoes(dados, None)
        .map_err(ErroAdmin::falha_externa)?
        .projetos;
    let texto = if lista.is_empty() {
        "Nenhum projeto cadastrado. Cadastre com: cba admin projeto cadastrar --nome <nome> \
         --pasta <caminho>"
            .to_string()
    } else {
        lista
            .iter()
            .map(|p| format!("{} — {}: {}", p.id, p.nome, resumo(p)))
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(Saida::nova(lista, texto))
}

pub(super) fn mostrar_projeto(dados: &DiretorioDados, r: &Recursos, id: &str) -> Resultado {
    let p = exigir(dados, id)?;
    let e = configuracoes::entregaveis_do_projeto(dados, &p.id).map_err(da_funcao)?;
    let mut avisos = Vec::new();
    let (ambiente, protecao) = match r.preparador() {
        Ok(prep) => {
            let a = analise::verificar_ambiente(dados, prep, &p.id)
                .map_err(|e| avisos.push(format!("ambiente do Claude não verificado: {e}")))
                .ok();
            let s = alteracoes::situacao_protecao(dados, prep, &p.id)
                .map_err(|e| avisos.push(format!("proteção não verificada: {e}")))
                .ok();
            (a, s)
        }
        Err(e) => {
            avisos.push(e.mensagem);
            (None, None)
        }
    };
    let mut texto = descrever_projeto(&p);
    texto.push_str(&format!(
        "\nEntregáveis: {} ({}{})",
        serde_json::to_value(e.entregaveis.metodologia)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default(),
        e.entregaveis.ids().collect::<Vec<_>>().join(", "),
        e.entregaveis
            .padrao
            .as_deref()
            .map(|p| format!("; padrão {p}"))
            .unwrap_or_default()
    ));
    if let Some(a) = &ambiente {
        texto.push_str(&if a.pronto {
            "\nAmbiente do Claude: preparado.".to_string()
        } else {
            format!(
                "\nAmbiente do Claude: falta {}. Prepare com: cba admin projeto ambiente {} preparar",
                a.pendencias.join("; "),
                p.id
            )
        });
    }
    if let Some(s) = &protecao {
        texto.push_str(&format!(
            "\nProteção contra edição: {}.",
            match (s.ligada, s.completa) {
                (false, _) => "desligada",
                (true, true) => "ligada",
                (true, false) => "ligada, mas incompleta",
            }
        ));
    }
    let dados_saida = json!({
        "projeto": p,
        "entregaveis": e.entregaveis,
        "entregaveisConfigurados": e.configurada,
        "ambiente": ambiente,
        "protecao": protecao,
    });
    let mut saida = Saida::nova(dados_saida, texto);
    saida.avisos = avisos;
    Ok(saida)
}

pub(super) fn cadastrar_projeto(
    dados: &DiretorioDados,
    pedido: &PedidoProjeto,
    simular: bool,
) -> Resultado {
    if pedido.nome.is_empty() {
        return Err(ErroAdmin::validacao("informe o nome do projeto (--nome)"));
    }
    if simular {
        let previa = primeiro_uso::previa_projeto(dados, pedido).map_err(da_funcao)?;
        let texto = descrever_previa(&previa);
        return Ok(Saida::nova(previa, texto));
    }
    if primeiro_uso::nome_em_uso(dados, &pedido.nome).map_err(ErroAdmin::falha_externa)? {
        return Err(ErroAdmin::conflito(format!(
            "já existe um projeto com o id \"{}\". Veja: cba admin projeto mostrar {}",
            cba_index::slug(&pedido.nome),
            cba_index::slug(&pedido.nome)
        )));
    }
    let feito = primeiro_uso::cadastrar_projeto(dados, pedido).map_err(|e| {
        if e.contains("base de conhecimento antes") {
            ErroAdmin::validacao(format!(
                "{e}. A base é escolhida no primeiro uso do app ou nas Configurações"
            ))
        } else {
            da_funcao(e)
        }
    })?;
    tracing::info!(
        pastas = feito.pastas.len(),
        analisados = feito.inventario.analisados,
        "projeto cadastrado pelo cba admin"
    );
    let texto = format!(
        "Projeto \"{}\" cadastrado ({}).\n{}\nPróximos passos:\n  cba admin projeto \
         repositorios {id} detectar\n  cba admin projeto ambiente {id} preparar --proteger\n  cba \
         admin projeto saude {id}",
        feito.nome,
        feito.id,
        descrever_inventario(&feito.inventario),
        id = feito.id
    );
    Ok(Saida::nova(feito, texto))
}

pub(super) fn editar_projeto(dados: &DiretorioDados, id: &str, e: &Entrada) -> Resultado {
    let atual = exigir(dados, id)?;
    let leitura = ["pasta", "exclusao", "inclusao"].iter().any(|o| e.sinal(o));
    let mascarar = sim_ou_nao(e, "mascarar-demanda")?;
    let atualizar = sim_ou_nao(e, "atualizar-codigo")?;
    if !leitura && mascarar.is_none() && atualizar.is_none() {
        return Err(ErroAdmin::uso(
            "nada a alterar: passe --pasta, --exclusao, --inclusao, --mascarar-demanda ou \
             --atualizar-codigo",
        ));
    }
    if e.simular() && !leitura {
        return Err(ErroAdmin::uso(
            "--simular mostra a prévia do que é analisado: passe --pasta, --exclusao ou --inclusao",
        ));
    }
    let ou_atual = |nome: &str, atual: Vec<String>| {
        if e.sinal(nome) {
            e.valores(nome).to_vec()
        } else {
            atual
        }
    };
    let ajuste = AjusteLeitura {
        projeto: atual.id.clone(),
        pastas: ou_atual(
            "pasta",
            atual
                .pastas
                .iter()
                .map(|p| p.caminho.to_string_lossy().into_owned())
                .collect(),
        ),
        exclusoes: ou_atual("exclusao", atual.exclusoes.clone()),
        inclusoes: ou_atual("inclusao", atual.inclusoes.clone()),
    };
    if e.simular() {
        let previa = configuracoes::previa_leitura(dados, &ajuste).map_err(da_funcao)?;
        let texto = descrever_previa(&previa);
        return Ok(Saida::nova(previa, texto));
    }
    let mut texto = Vec::new();
    let mut inventario = None;
    if leitura {
        let feito = configuracoes::salvar_leitura(dados, &ajuste).map_err(da_funcao)?;
        texto.push(format!(
            "O que é analisado foi ajustado. {}",
            descrever_inventario(&feito.inventario)
        ));
        inventario = Some(feito);
    }
    if let Some(v) = mascarar {
        configuracoes::salvar_mascarar_demanda(dados, &atual.id, v).map_err(da_funcao)?;
        texto.push(format!(
            "Máscara dos dados pessoais da demanda {}.",
            if v { "ligada" } else { "desligada" }
        ));
    }
    if let Some(v) = atualizar {
        configuracoes::salvar_atualizar_codigo(dados, &atual.id, v).map_err(da_funcao)?;
        texto.push(format!(
            "Atualização do código ao iniciar a sessão {}.",
            if v { "ligada" } else { "desligada" }
        ));
    }
    let p = exigir(dados, id)?;
    Ok(Saida::nova(
        json!({"projeto": p, "cadastrado": inventario}),
        texto.join("\n"),
    ))
}

/// Monta um repositório de código das opções: `--url`, `--caminho` ou o
/// remoto git de `--pasta`, com a conexão.
fn repositorio_das_opcoes(
    e: &Entrada,
    conexao: Option<&Conexao>,
    pasta: Option<&Path>,
) -> Result<RepositorioCodigo, ErroAdmin> {
    let url = e.valor("url").map(str::trim).filter(|u| !u.is_empty());
    let caminho = e.valor("caminho").map(str::trim).filter(|c| !c.is_empty());
    let mut repo = match (url, caminho) {
        (Some(_), Some(_)) => {
            return Err(ErroAdmin::uso("use --url ou --caminho, não os dois"));
        }
        (Some(u), None) => RepositorioCodigo::da_url(u).ok_or_else(|| {
            ErroAdmin::validacao(format!(
                "URL de clone inválida: \"{u}\" (use https://host/dono/repo.git ou \
                 git@host:dono/repo.git)"
            ))
        })?,
        (None, Some(c)) => RepositorioCodigo {
            caminho: c.trim_matches('/').to_string(),
            ..Default::default()
        },
        (None, None) => {
            let pasta = pasta.ok_or_else(|| {
                ErroAdmin::uso("informe --url, --caminho ou a --pasta de um clone git")
            })?;
            let remoto = cba_index::remotos_git(pasta).into_iter().next();
            remoto
                .as_deref()
                .and_then(RepositorioCodigo::da_url)
                .ok_or_else(|| {
                    ErroAdmin::validacao(format!(
                        "a pasta {} não tem um remoto git de onde tirar o repositório: informe \
                         --url ou --caminho",
                        pasta.display()
                    ))
                })?
        }
    };
    if let Some(c) = conexao {
        repo.conexao = c.id.clone();
    }
    repo.pasta = pasta.map(Path::to_path_buf);
    if let Some(b) = e.valor("branch") {
        repo.branch = b.trim().to_string();
    }
    Ok(repo)
}

/// Põe no repositório o que vem da conexão (forja e host), como a gravação vai
/// fazer, para achar o de mesma chave já cadastrado.
fn com_conexao(
    repo: RepositorioCodigo,
    dados: &DiretorioDados,
) -> Result<RepositorioCodigo, ErroAdmin> {
    let mut r = Repositorios {
        codigo: vec![repo],
        ..Default::default()
    };
    conexoes::aplicar_conexoes(
        &mut r,
        &conexoes::conexoes(dados).map_err(ErroAdmin::falha_externa)?,
    )
    .map_err(da_funcao)?;
    Ok(r.codigo.remove(0))
}

fn gravar_repositorios(
    dados: &DiretorioDados,
    id: &str,
    novos: Repositorios,
    o_que: &str,
) -> Resultado {
    let gravados = repositorios::salvar_repositorios(dados, id, novos).map_err(da_funcao)?;
    let texto = format!("{o_que}\n{}", descrever_repositorios(&gravados));
    Ok(Saida::nova(gravados, texto))
}

pub(super) fn repositorios_do_projeto(
    dados: &DiretorioDados,
    r: &Recursos,
    id: &str,
    e: &Entrada,
) -> Resultado {
    let p = exigir(dados, id)?;
    let operacao = e.argumento("operacao").unwrap_or_default();
    let so_em = |permitidas: &[&str]| -> Result<(), ErroAdmin> {
        for o in ["conexao", "url", "caminho", "branch", "pasta"] {
            if e.sinal(o) && !permitidas.contains(&o) {
                return Err(ErroAdmin::uso(format!(
                    "--{o} não vale em repositorios {operacao}"
                )));
            }
        }
        Ok(())
    };
    match operacao {
        "detectar" => {
            so_em(&["pasta"])?;
            let pastas: Vec<PathBuf> = match e.valor("pasta") {
                Some(pasta) => vec![PathBuf::from(pasta.trim())],
                None => p
                    .pastas
                    .iter()
                    .filter(|p| p.existe)
                    .map(|p| p.caminho.clone())
                    .collect(),
            };
            let mut achados: Vec<repositorios::RepoDetectado> = Vec::new();
            for pasta in &pastas {
                for d in repositorios::detectar_repositorios(pasta).map_err(da_funcao)? {
                    if !achados.iter().any(|a| a.caminho == d.caminho) {
                        achados.push(d);
                    }
                }
            }
            let texto = if achados.is_empty() {
                "Nenhum repositório git nas pastas.".to_string()
            } else {
                achados
                    .iter()
                    .map(|d| {
                        format!(
                            "{}: {}{}\n  cba admin projeto repositorios {} definir --conexao \
                             <conexao> --pasta {}",
                            d.caminho.display(),
                            d.remoto.as_deref().unwrap_or("sem remoto"),
                            d.branch
                                .as_deref()
                                .map(|b| format!(", branch {b}"))
                                .unwrap_or_default(),
                            p.id,
                            d.caminho.display()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            Ok(Saida::nova(achados, texto))
        }
        "prontidao" => {
            so_em(&[])?;
            let pr = repositorios::prontidao(dados, &p.id, &r.ferramentas).map_err(da_funcao)?;
            let texto = descrever_prontidao(&pr);
            if pr.pronta() {
                Ok(Saida::nova(pr, texto))
            } else {
                Err(ErroAdmin::falha_externa(format!(
                    "a conferência das integrações de \"{}\" falhou:\n{}",
                    p.id,
                    texto.trim_end()
                ))
                .com_detalhes(pr))
            }
        }
        "definir" => {
            so_em(&["conexao", "url", "caminho", "branch", "pasta"])?;
            let conexao = e
                .valor("conexao")
                .map(|c| exigir_conexao(dados, c))
                .transpose()?;
            let pasta = e.valor("pasta").map(|p| PathBuf::from(p.trim()));
            let novo = repositorio_das_opcoes(e, conexao.as_ref(), pasta.as_deref())?;
            let chave = com_conexao(novo.clone(), dados)?.chave();
            let mut repos = p.repositorios.clone();
            let o_que = match repos.codigo.iter_mut().find(|c| c.chave() == chave) {
                Some(existente) => {
                    // Só muda o que foi passado.
                    if conexao.is_some() {
                        existente.conexao = novo.conexao;
                    }
                    if novo.pasta.is_some() {
                        existente.pasta = novo.pasta;
                    }
                    if e.sinal("branch") {
                        existente.branch = novo.branch;
                    }
                    if e.sinal("url") {
                        existente.url_clone = novo.url_clone;
                    }
                    format!("Repositório {} atualizado.", existente.rotulo())
                }
                None => {
                    if conexao.is_none() {
                        return Err(ErroAdmin::uso(
                            "um repositório novo precisa de --conexao (veja cba admin conexao \
                             listar)",
                        ));
                    }
                    if novo.pasta.is_none() {
                        return Err(ErroAdmin::uso(
                            "um repositório novo precisa de --pasta (a pasta local do clone)",
                        ));
                    }
                    let o_que = format!("Repositório {} acrescentado.", novo.rotulo());
                    repos.codigo.push(novo);
                    o_que
                }
            };
            gravar_repositorios(dados, &p.id, repos, &o_que)
        }
        outra => Err(ErroAdmin::uso(format!(
            "operação desconhecida em repositorios: {outra}. Use definir, detectar ou prontidao"
        ))),
    }
}

pub(super) fn definir_rastreador(dados: &DiretorioDados, id: &str, e: &Entrada) -> Resultado {
    let p = exigir(dados, id)?;
    let conexao = exigir_conexao(
        dados,
        e.valor("conexao")
            .ok_or_else(|| ErroAdmin::uso("falta a opção --conexao ID"))?,
    )?;
    let kind: TrackerKind = conexao.tipo.parse().map_err(|_| {
        ErroAdmin::validacao(format!(
            "a conexão \"{}\" ({}) não é um rastreador de demandas: use uma conexão GitHub, \
             GitLab ou Jira",
            conexao.nome, conexao.tipo
        ))
    })?;
    let chave = e.valor("chave").map(str::trim).filter(|c| !c.is_empty());
    let jira_so = ["jql", "sprint-ativa", "max-issues"];
    if kind != TrackerKind::Jira
        && let Some(o) = jira_so.iter().find(|o| e.sinal(o))
    {
        return Err(ErroAdmin::uso(format!(
            "--{o} só vale com uma conexão Jira"
        )));
    }
    if e.sinal("jql") && e.sinal("sprint-ativa") {
        return Err(ErroAdmin::uso("use --jql ou --sprint-ativa, não os dois"));
    }
    // Mesmo tipo: parte do cadastrado (mapa de tipos, campos do Jira...).
    let atual = p.repositorios.tracker.clone().filter(|t| t.kind() == kind);
    let sem_chave = || {
        ErroAdmin::uso(format!(
            "falta a opção --chave CHAVE ({})",
            match kind {
                TrackerKind::Github => "dono/repo",
                TrackerKind::Gitlab => "grupo/projeto",
                TrackerKind::Jira => "a chave do projeto no Jira, como FAT",
            }
        ))
    };
    let mut tracker = match (kind, atual) {
        (_, Some(t)) => t,
        (TrackerKind::Github, None) => TrackerConfig::Github(GithubConfig::default()),
        (TrackerKind::Gitlab, None) => TrackerConfig::Gitlab(GitlabConfig::default()),
        (TrackerKind::Jira, None) => TrackerConfig::Jira(JiraConfig::default()),
    };
    match &mut tracker {
        TrackerConfig::Github(g) => {
            g.conexao = conexao.id.clone();
            if let Some(c) = chave {
                g.repo = c.to_string();
            } else if g.repo.is_empty() {
                return Err(sem_chave());
            }
        }
        TrackerConfig::Gitlab(g) => {
            g.conexao = conexao.id.clone();
            if let Some(c) = chave {
                g.path = c.trim_matches('/').to_string();
            } else if g.path.is_empty() {
                return Err(sem_chave());
            }
        }
        TrackerConfig::Jira(j) => {
            j.conexao = conexao.id.clone();
            if let Some(c) = chave {
                j.project_key = c.to_string();
            } else if j.project_key.is_empty() {
                return Err(sem_chave());
            }
            if let Some(jql) = e.valor("jql") {
                j.jql = jql.trim().to_string();
                j.active_sprint_only = false;
            }
            if e.sinal("sprint-ativa") {
                j.active_sprint_only = true;
            }
            if let Some(n) = e.valor("max-issues") {
                j.max_issues = n.trim().parse().map_err(|_| {
                    ErroAdmin::uso(format!("--max-issues espera um número, recebeu \"{n}\""))
                })?;
            }
        }
    }
    let mut repos = p.repositorios.clone();
    repos.tracker = Some(tracker);
    gravar_repositorios(dados, &p.id, repos, "Demandas conectadas.")
}

pub(super) fn definir_docs(dados: &DiretorioDados, id: &str, e: &Entrada) -> Resultado {
    let p = exigir(dados, id)?;
    let do_repositorio = ["conexao", "url", "caminho", "pasta", "branch"];
    let usa_repositorio = do_repositorio.iter().any(|o| e.sinal(o));
    let mut repos = p.repositorios.clone();
    let o_que = if e.sinal("remover") {
        if let Some(o) = do_repositorio
            .iter()
            .chain(&["codigo", "subpasta"])
            .find(|o| e.sinal(o))
        {
            return Err(ErroAdmin::uso(format!("--remover não combina com --{o}")));
        }
        repos.docs = None;
        "Destino da documentação removido."
    } else if let Some(codigo) = e.valor("codigo") {
        if usa_repositorio {
            return Err(ErroAdmin::uso(
                "--codigo (subpasta de um repositório de código) não combina com --conexao, \
                 --url, --caminho, --pasta ou --branch (repositório próprio)",
            ));
        }
        repos.docs = Some(DestinoDocs::Subpasta {
            codigo: codigo.trim().to_string(),
            subpasta: e.valor("subpasta").unwrap_or_default().trim().to_string(),
        });
        "Destino da documentação definido."
    } else if usa_repositorio {
        let conexao = exigir_conexao(
            dados,
            e.valor("conexao").ok_or_else(|| {
                ErroAdmin::uso("o repositório da documentação precisa de --conexao")
            })?,
        )?;
        let pasta = e.valor("pasta").map(|p| PathBuf::from(p.trim()));
        let repositorio = repositorio_das_opcoes(e, Some(&conexao), pasta.as_deref())?;
        repos.docs = Some(DestinoDocs::Repositorio {
            repositorio,
            subpasta: e.valor("subpasta").unwrap_or_default().trim().to_string(),
        });
        "Destino da documentação definido."
    } else {
        return Err(ErroAdmin::uso(
            "informe o destino: --conexao (repositório próprio), --codigo com --subpasta \
             (pasta num repositório de código) ou --remover",
        ));
    };
    gravar_repositorios(dados, &p.id, repos, o_que)
}

/// `TIPO=VALOR`.
fn par<'a>(opcao: &str, v: &'a str) -> Result<(&'a str, &'a str), ErroAdmin> {
    v.split_once('=')
        .map(|(t, x)| (t.trim(), x.trim()))
        .filter(|(t, _)| !t.is_empty())
        .ok_or_else(|| ErroAdmin::uso(format!("--{opcao} espera TIPO=VALOR, recebeu \"{v}\"")))
}

fn do_catalogo(tipo: &str) -> Result<(), ErroAdmin> {
    if entregaveis::tipo(tipo).is_some() {
        return Ok(());
    }
    Err(ErroAdmin::validacao(format!(
        "tipo de entregável desconhecido: \"{tipo}\". Tipos: {}",
        entregaveis::CATALOGO
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

fn de_texto<T: serde::de::DeserializeOwned>(
    opcao: &str,
    v: &str,
    aceitos: &str,
) -> Result<T, ErroAdmin> {
    serde_json::from_value(Value::String(v.trim().to_string())).map_err(|_| {
        ErroAdmin::validacao(format!(
            "--{opcao}: valor desconhecido \"{v}\". Use {aceitos}"
        ))
    })
}

pub(super) fn ajustar_entregaveis(dados: &DiretorioDados, id: &str, e: &Entrada) -> Resultado {
    let p = exigir(dados, id)?;
    let vista = configuracoes::entregaveis_do_projeto(dados, &p.id).map_err(da_funcao)?;
    let opcoes = [
        "metodologia",
        "ligar",
        "desligar",
        "padrao",
        "template",
        "destino",
    ];
    let descrever = |x: &cba_index::Entregaveis| {
        let mut t = format!(
            "Metodologia: {}\n",
            serde_json::to_value(x.metodologia)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default()
        );
        for tipo in &x.tipos {
            t.push_str(&format!(
                "  {}{}: {}{}\n",
                tipo.tipo,
                if x.padrao.as_deref() == Some(tipo.tipo.as_str()) {
                    " (padrão)"
                } else {
                    ""
                },
                serde_json::to_value(tipo.destino)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default(),
                tipo.template
                    .as_deref()
                    .map(|t| format!(", template {t}"))
                    .unwrap_or_default()
            ));
        }
        t
    };
    if !opcoes.iter().any(|o| e.sinal(o)) {
        let texto = descrever(&vista.entregaveis);
        return Ok(Saida::nova(vista, texto));
    }
    let mut x = vista.entregaveis;
    if let Some(m) = e.valor("metodologia") {
        let m: Metodologia = de_texto("metodologia", m, "agil, rup ou personalizado")?;
        x = entregaveis::aplicar(&x, m);
    }
    let mut manual = false;
    for t in e.valores("ligar") {
        let t = t.trim();
        do_catalogo(t)?;
        if x.habilitado(t).is_none() {
            x.tipos.push(TipoHabilitado::novo(t));
        }
        manual = true;
    }
    for t in e.valores("desligar") {
        let t = t.trim();
        do_catalogo(t)?;
        x.tipos.retain(|h| h.tipo != t);
        manual = true;
    }
    let habilitado = |x: &mut cba_index::Entregaveis, t: &str, opcao: &str| {
        do_catalogo(t)?;
        x.tipos.iter().position(|h| h.tipo == t).ok_or_else(|| {
            ErroAdmin::validacao(format!(
                "--{opcao}: o tipo \"{t}\" não está habilitado; ligue-o com --ligar {t}"
            ))
        })
    };
    for v in e.valores("template") {
        let (t, arquivo) = par("template", v)?;
        let i = habilitado(&mut x, t, "template")?;
        x.tipos[i].template = (!arquivo.is_empty()).then(|| arquivo.to_string());
    }
    for v in e.valores("destino") {
        let (t, d) = par("destino", v)?;
        let i = habilitado(&mut x, t, "destino")?;
        x.tipos[i].destino = de_texto::<Destino>(
            "destino",
            d,
            "exportar, repositorio_docs ou comentario_rastreador",
        )?;
    }
    if let Some(t) = e.valor("padrao") {
        x.padrao = Some(t.trim().to_string());
        manual = true;
    }
    if manual {
        // Mudar um tipo à mão: a normalização passa para Personalizado se não
        // bater mais com a predefinição.
        x = entregaveis::normalizar(x);
    }
    let gravada = configuracoes::salvar_entregaveis(dados, &p.id, x).map_err(da_funcao)?;
    let texto = format!("Entregáveis gravados.\n{}", descrever(&gravada));
    Ok(Saida::nova(
        json!({"entregaveis": gravada, "configurada": true}),
        texto,
    ))
}

pub(super) fn ambiente_do_projeto(
    dados: &DiretorioDados,
    r: &Recursos,
    id: &str,
    e: &Entrada,
) -> Resultado {
    let p = exigir(dados, id)?;
    let operacao = e.argumento("operacao").unwrap_or_default();
    if !matches!(operacao, "preparar" | "desfazer" | "verificar") {
        return Err(ErroAdmin::uso(format!(
            "operação desconhecida em ambiente: {operacao}. Use preparar, desfazer ou verificar"
        )));
    }
    if operacao != "preparar" {
        for o in ["proteger", "simular"] {
            if e.sinal(o) {
                return Err(ErroAdmin::uso(format!(
                    "--{o} só vale em ambiente preparar"
                )));
            }
        }
    }
    if operacao != "desfazer" && e.confirmar() {
        return Err(ErroAdmin::uso("--confirmar só vale em ambiente desfazer"));
    }
    if operacao == "desfazer" {
        e.exigir_confirmacao(&format!(
            "Desfaria o ambiente do Claude do projeto \"{}\": desliga a proteção contra edição e \
             tira o servidor MCP e, se for o último projeto, os hooks",
            p.id
        ))?;
    }
    let prep = r.preparador()?;
    match operacao {
        "verificar" => {
            let a = analise::verificar_ambiente(dados, prep, &p.id).map_err(da_funcao)?;
            let s = alteracoes::situacao_protecao(dados, prep, &p.id).map_err(da_funcao)?;
            let texto = format!(
                "{}\nProteção contra edição: {}.",
                if a.pronto {
                    "Ambiente do Claude preparado.".to_string()
                } else {
                    format!(
                        "Falta preparar o ambiente do Claude: {}.\nPrepare com: cba admin \
                         projeto ambiente {} preparar",
                        a.pendencias.join("; "),
                        p.id
                    )
                },
                if s.ligada { "ligada" } else { "desligada" }
            );
            Ok(Saida::nova(json!({"ambiente": a, "protecao": s}), texto))
        }
        "preparar" if e.simular() => {
            let plano = analise::planejar_preparo(dados, prep, &p.id).map_err(da_funcao)?;
            let texto = format!(
                "O preparo mudaria (nada foi gravado):\n{}{}",
                descrever_alteracoes(&plano),
                if e.sinal("proteger") {
                    "\n  e ligaria a proteção contra edição"
                } else {
                    ""
                }
            );
            Ok(Saida::nova(json!({"preparo": plano}), texto))
        }
        "preparar" => {
            // Sob a trava e com o aviso às telas, que releem o projeto.
            let (preparo, protecao) = crate::travado::alterar(dados, Mudanca::Projetos, || {
                let preparo = analise::preparar_ambiente(dados, prep, &p.id)?;
                let protecao = if e.sinal("proteger") {
                    Some(alteracoes::mudar_protecao(dados, prep, &p.id, true)?)
                } else {
                    None
                };
                Ok((preparo, protecao))
            })
            .map_err(da_funcao)?;
            tracing::info!(
                mudou = preparo.houve_mudanca(),
                protecao = protecao.is_some(),
                "ambiente do projeto preparado pelo cba admin"
            );
            let texto = format!(
                "Ambiente do Claude preparado:\n{}{}",
                descrever_alteracoes(&preparo),
                match &protecao {
                    Some(s) if s.completa => "\nProteção contra edição ligada.",
                    Some(_) => "\nProteção contra edição ligada, mas incompleta.",
                    None => "",
                }
            );
            Ok(Saida::nova(
                json!({"preparo": preparo, "protecao": protecao}),
                texto,
            ))
        }
        _ => {
            let feito = crate::travado::alterar(dados, Mudanca::Projetos, || {
                configuracoes::desfazer_ambiente(dados, prep, &p.id)
            })
            .map_err(da_funcao)?;
            let texto = if feito.igual_ao_antes {
                "Ambiente desfeito: a configuração do Claude voltou a ser a de antes.".to_string()
            } else {
                "Ambiente desfeito, com ressalvas (veja os avisos).".to_string()
            };
            let mut saida = Saida::nova(&feito, texto);
            saida.avisos = feito.avisos.clone();
            Ok(saida)
        }
    }
}

/// Um item da Saúde do cadastro com o comando que conserta.
#[derive(Debug, Serialize)]
struct ItemComOrientacao {
    #[serde(flatten)]
    item: ItemSaude,
    /// O que fazer, em comando do `cba admin` quando dá; `null` no item ok.
    orientacao: Option<String>,
}

fn orientacao(item: &ItemSaude, p: &ProjetoConfig) -> Option<String> {
    let id = &p.id;
    let prontidao = format!(
        "Veja o passo que falhou e a orientação dele: cba admin projeto repositorios {id} prontidao"
    );
    let acessos = " O token é o global do host: confira-o em Configurações › Acessos.";
    match (item.id.as_str(), item.estado) {
        (_, EstadoItem::Ok) => None,
        ("codigo", EstadoItem::Neutro) if p.repositorios.codigo.is_empty() => Some(format!(
            "Opcional. Veja os repositórios das pastas com: cba admin projeto repositorios {id} \
             detectar; e acrescente com: cba admin projeto repositorios {id} definir --conexao \
             <conexao> --pasta <pasta>"
        )),
        ("demandas", EstadoItem::Neutro) if p.repositorios.tracker.is_none() => Some(format!(
            "Opcional. Conecte com: cba admin projeto rastreador {id} --conexao <conexao> --chave \
             <chave>"
        )),
        ("codigo" | "demandas" | "docs", EstadoItem::Problema) => Some(format!(
            "{prontidao}.{}",
            if item.acessos == Some(true) {
                acessos
            } else {
                ""
            }
        )),
        ("codigo" | "demandas" | "docs", _) => Some(format!("Confira de novo: {prontidao}")),
        ("leitura", _) => Some(format!(
            "Passe a lista nova de pastas (as que ficam e as novas): cba admin projeto editar \
             {id} --pasta <caminho> [--pasta <caminho>…]"
        )),
        ("agente", EstadoItem::Problema) => Some(format!(
            "cba admin projeto ambiente {id} preparar --proteger"
        )),
        ("agente", _) => Some(format!(
            "Veja o que falta com: cba admin projeto ambiente {id} verificar"
        )),
        _ => None,
    }
}

pub(super) fn saude_do_projeto(dados: &DiretorioDados, r: &Recursos, id: &str) -> Resultado {
    let p = exigir(dados, id)?;
    let conferido = saude::conferir(dados, r.preparador.as_ref().ok(), &r.ferramentas, &p.id)
        .map_err(da_funcao)?;
    let itens: Vec<ItemComOrientacao> = conferido
        .itens()
        .into_iter()
        .map(|item| ItemComOrientacao {
            orientacao: orientacao(&item, &conferido.projeto),
            item,
        })
        .collect();
    let pendencias = itens
        .iter()
        .filter(|i| i.item.estado == EstadoItem::Problema)
        .count();
    let verde = itens.iter().all(|i| i.item.estado == EstadoItem::Ok);
    let mut texto = format!(
        "Saúde do cadastro de \"{}\": {}.\n",
        p.nome,
        if verde {
            "tudo certo".to_string()
        } else if pendencias == 0 {
            "sem pendências".to_string()
        } else {
            plural(pendencias, "pendência", "pendências")
        }
    );
    for i in &itens {
        let marca = match i.item.estado {
            EstadoItem::Ok => "ok",
            EstadoItem::Problema => "!!",
            EstadoItem::Neutro => "--",
        };
        texto.push_str(&format!("[{marca}] {} — {}\n", i.item.titulo, i.item.texto));
        if let Some(o) = &i.orientacao {
            texto.push_str(&format!("     → {o}\n"));
        }
    }
    let mut saida = Saida::nova(
        json!({
            "projeto": p.id,
            "verde": verde,
            "pendencias": pendencias,
            "itens": itens,
            "erros": conferido.erros,
        }),
        texto,
    );
    saida.avisos = conferido.erros;
    Ok(saida)
}

pub(super) fn mapear_projeto(dados: &DiretorioDados, id: &str) -> Resultado {
    let p = exigir(dados, id)?;
    let mapa = projeto::mapear_projeto(dados, &p.id).map_err(da_funcao)?;
    let m = &mapa.modulo;
    let texto = format!(
        "Mapa de \"{}\" gerado: {}, {} na raiz{}.",
        p.id,
        plural(m.arquivos, "arquivo", "arquivos"),
        plural(m.subpastas.len(), "subpasta", "subpastas"),
        if m.linguagens.is_empty() {
            String::new()
        } else {
            format!(
                " ({})",
                m.linguagens
                    .iter()
                    .take(5)
                    .map(|c| format!("{} {}", c.rotulo, c.quantidade))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    );
    Ok(Saida::nova(mapa, texto))
}

pub(super) fn descadastrar_projeto(
    dados: &DiretorioDados,
    r: &Recursos,
    id: &str,
    e: &Entrada,
) -> Resultado {
    let p = exigir(dados, id)?;
    e.exigir_confirmacao(&format!(
        "Descadastraria o projeto \"{}\": desfaz o ambiente do Claude (proteção, servidor MCP e \
         hooks) e apaga o cadastro, o inventário e o mapa. Os documentos na base ficam",
        p.id
    ))?;
    let feito = configuracoes::descadastrar(dados, r.preparador()?, &p.id).map_err(da_funcao)?;
    let texto = format!(
        "Projeto \"{}\" descadastrado.{}",
        p.id,
        feito
            .documentos
            .as_ref()
            .map(|d| format!(" Os documentos continuam em {}.", d.display()))
            .unwrap_or_default()
    );
    let mut saida = Saida::nova(&feito, texto);
    saida.avisos = feito.ambiente.avisos.clone();
    Ok(saida)
}

#[cfg(test)]
#[path = "projeto_tests.rs"]
mod tests;
