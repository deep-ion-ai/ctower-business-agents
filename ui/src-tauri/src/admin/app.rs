//! Grupo `app` do `cba admin`: a situação geral do app (#493), com as
//! pendências, o cliente de IA e a conclusão do primeiro uso (#496).
//!
//! As ações chamam as funções do primeiro uso ([`crate::primeiro_uso`]), as
//! mesmas que o assistente da tela chama.

use std::path::{Path, PathBuf};

use cba_core::dados::DiretorioDados;
use serde::Serialize;
use serde_json::json;

use super::registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo};
use super::saida::{ErroAdmin, Resultado, Saida};
use crate::comando_terminal::{self, SituacaoComando};
use crate::primeiro_uso::{self, ClientePreferido, Situacao};

pub const GRUPO: Grupo = Grupo {
    nome: "app",
    descricao: "situação e configuração geral do app",
    acoes: &[
        Acao {
            nome: "situacao",
            descricao: "Mostra a versão, o diretório de dados, a base de conhecimento, o cliente \
                        de IA, os projetos cadastrados, as conexões, se o comando cba está no \
                        terminal e o que falta para o app ficar pronto (pendências, cada uma \
                        com o comando que resolve).",
            retorno: "versao, diretorioDados, base, baseSugerida, cliente, primeiroUsoConcluido, \
                      projetos [{id, nome}], conexoes (quantidade), comandoNoTerminal, pronto \
                      (sem pendências) e pendencias [{id, mensagem, orientacao}]",
            argumentos: &[],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: situacao,
        },
        Acao {
            nome: "cliente",
            descricao: "Escolhe como conversar com a IA, como o primeiro passo do assistente: \
                        claude-code (Claude Code no terminal do app, o recomendado) ou \
                        claude-desktop.",
            retorno: "cliente (terminalEmbutido ou claudeDesktop, como em situacao)",
            argumentos: &[Argumento {
                nome: "cliente",
                descricao: "claude-code ou claude-desktop",
                obrigatorio: true,
            }],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: cliente,
        },
        Acao {
            nome: "primeiro-uso",
            descricao: "concluir: marca o primeiro uso como concluído, e o app passa a abrir \
                        direto no Início. Exige a base escolhida (cba admin base configurar); \
                        os projetos podem ser cadastrados depois.",
            retorno: "primeiroUsoConcluido (true)",
            argumentos: &[Argumento {
                nome: "operacao",
                descricao: "concluir",
                obrigatorio: true,
            }],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: primeiro_uso_acao,
        },
    ],
};

/// Algo que falta para o app ficar pronto, com o comando que resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pendencia {
    /// `cliente`, `base`, `primeiro_uso` ou `projeto`.
    pub id: &'static str,
    pub mensagem: String,
    pub orientacao: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SituacaoApp {
    versao: &'static str,
    diretorio_dados: PathBuf,
    #[serde(flatten)]
    situacao: Situacao,
    conexoes: usize,
    comando_no_terminal: SituacaoComando,
    pronto: bool,
    pendencias: Vec<Pendencia>,
}

/// Um caminho como argumento de shell: entre aspas se tiver espaço.
pub(super) fn arg_caminho(p: &Path) -> String {
    let t = p.display().to_string();
    if t.chars().any(char::is_whitespace) {
        format!("\"{t}\"")
    } else {
        t
    }
}

/// O que falta, na ordem do assistente: cliente, base, conclusão e projeto.
pub fn pendencias(s: &Situacao) -> Vec<Pendencia> {
    let mut v = Vec::new();
    if s.cliente.is_none() {
        v.push(Pendencia {
            id: "cliente",
            mensagem: "o cliente de IA não foi escolhido".into(),
            orientacao: "cba admin app cliente claude-code (ou claude-desktop)".into(),
        });
    }
    match &s.base {
        None => v.push(Pendencia {
            id: "base",
            mensagem: "a pasta da base de conhecimento não foi escolhida".into(),
            orientacao: format!(
                "cba admin base configurar {}",
                s.base_sugerida
                    .as_deref()
                    .map_or_else(|| "<pasta>".into(), arg_caminho)
            ),
        }),
        Some(b) if !b.is_dir() => v.push(Pendencia {
            id: "base",
            mensagem: format!("a pasta da base ({}) não existe mais", b.display()),
            orientacao: format!(
                "cba admin base configurar {} (recria a pasta) ou cba admin base trocar <pasta> \
                 --modo reapontar --confirmar",
                arg_caminho(b)
            ),
        }),
        Some(_) => {}
    }
    if !s.primeiro_uso_concluido {
        v.push(Pendencia {
            id: "primeiro_uso",
            mensagem: "o primeiro uso não foi concluído: o app abre no assistente".into(),
            orientacao: "cba admin app primeiro-uso concluir".into(),
        });
    }
    if s.projetos.is_empty() {
        v.push(Pendencia {
            id: "projeto",
            mensagem: "nenhum projeto cadastrado".into(),
            orientacao: "cba admin projeto cadastrar --nome <nome> --pasta <caminho>".into(),
        });
    }
    v
}

pub(super) fn nome_do_cliente(c: Option<ClientePreferido>) -> &'static str {
    match c {
        Some(ClientePreferido::TerminalEmbutido) => "Claude Code no terminal do app",
        Some(ClientePreferido::ClaudeDesktop) => "Claude Desktop",
        None => "não escolhido",
    }
}

fn situacao(ctx: &Contexto, _: &Entrada) -> Resultado {
    let (dados, texto) = situacao_do_app(&ctx.dados).map_err(ErroAdmin::falha_externa)?;
    Ok(Saida::nova(dados, texto))
}

/// O texto legível do `cba admin app situacao`, também o `{{situacao}}` do
/// assistente de configuração (#498).
pub fn texto_da_situacao(dados: &DiretorioDados) -> Result<String, String> {
    situacao_do_app(dados).map(|(_, texto)| texto)
}

fn situacao_do_app(dados: &DiretorioDados) -> Result<(SituacaoApp, String), String> {
    let s = primeiro_uso::situacao(dados)?;
    let conexoes = crate::conexoes::conexoes(dados)?.len();
    let comando = comando_terminal::situacao();
    let pendencias = pendencias(&s);
    let mut texto = format!(
        "{} {}\nDiretório de dados: {}\n",
        cba_core::PRODUTO,
        cba_core::VERSAO,
        dados.raiz().display()
    );
    texto.push_str(&match &s.base {
        Some(b) => format!("Base de conhecimento: {}\n", b.display()),
        None => "Base de conhecimento: não escolhida\n".into(),
    });
    texto.push_str(&format!("Cliente de IA: {}\n", nome_do_cliente(s.cliente)));
    texto.push_str(&format!(
        "Primeiro uso: {}\n",
        if s.primeiro_uso_concluido {
            "concluído"
        } else {
            "pendente"
        }
    ));
    if s.projetos.is_empty() {
        texto.push_str("Projetos: nenhum cadastrado\n");
    } else {
        texto.push_str(&format!("Projetos ({}):\n", s.projetos.len()));
        for p in &s.projetos {
            texto.push_str(&format!("  {} ({})\n", p.nome, p.id));
        }
    }
    texto.push_str(&format!("Conexões: {conexoes}\n"));
    texto.push_str(&format!("Comando cba no terminal: {}\n", comando.resumo()));
    if pendencias.is_empty() {
        texto.push_str("Pronto: sim");
    } else {
        texto.push_str(&format!("Pronto: não ({} pendências)", pendencias.len()));
        for p in &pendencias {
            texto.push_str(&format!(
                "\n  - {}. Resolva com: {}",
                p.mensagem, p.orientacao
            ));
        }
    }
    Ok((
        SituacaoApp {
            versao: cba_core::VERSAO,
            diretorio_dados: dados.raiz().to_path_buf(),
            situacao: s,
            conexoes,
            comando_no_terminal: comando,
            pronto: pendencias.is_empty(),
            pendencias,
        },
        texto,
    ))
}

fn cliente(ctx: &Contexto, e: &Entrada) -> Resultado {
    let valor = e.argumento("cliente").unwrap_or_default().trim();
    let escolhido = match valor.to_lowercase().as_str() {
        "claude-code" => ClientePreferido::TerminalEmbutido,
        "claude-desktop" => ClientePreferido::ClaudeDesktop,
        _ => {
            return Err(ErroAdmin::uso(format!(
                "cliente desconhecido: {valor}. Use claude-code ou claude-desktop. Veja: cba \
                 admin app cliente --help"
            )));
        }
    };
    primeiro_uso::escolher_cliente(&ctx.dados, escolhido).map_err(ErroAdmin::falha_externa)?;
    Ok(Saida::nova(
        json!({ "cliente": escolhido }),
        format!("Cliente de IA: {}.", nome_do_cliente(Some(escolhido))),
    ))
}

fn primeiro_uso_acao(ctx: &Contexto, e: &Entrada) -> Resultado {
    let operacao = e.argumento("operacao").unwrap_or_default().trim();
    if operacao != "concluir" {
        return Err(ErroAdmin::uso(format!(
            "operação desconhecida: {operacao}. Use: cba admin app primeiro-uso concluir"
        )));
    }
    primeiro_uso::concluir_primeiro_uso(&ctx.dados).map_err(|m| {
        if m.contains("ilegív") || m.contains("inacessív") || m.contains("não foi possível") {
            ErroAdmin::falha_externa(m)
        } else {
            ErroAdmin::validacao(format!(
                "{m}. Use: cba admin base configurar <pasta> (veja cba admin app situacao)"
            ))
        }
    })?;
    Ok(Saida::nova(
        json!({ "primeiroUsoConcluido": true }),
        "Primeiro uso concluído: o app abre direto no Início.",
    ))
}
