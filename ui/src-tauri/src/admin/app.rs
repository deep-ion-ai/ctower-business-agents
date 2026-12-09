//! Grupo `app` do `cba admin`: a situação geral do app (#493). A #496
//! acrescenta as ações de configuração do app e da base.

use std::path::PathBuf;

use serde::Serialize;

use super::registro::{Acao, Contexto, Credencial, Entrada, Grupo};
use super::saida::{ErroAdmin, Resultado, Saida};
use crate::comando_terminal::{self, SituacaoComando};
use crate::primeiro_uso::{self, ClientePreferido, Situacao};

pub const GRUPO: Grupo = Grupo {
    nome: "app",
    descricao: "situação e configuração geral do app",
    acoes: &[Acao {
        nome: "situacao",
        descricao: "Mostra a versão, o diretório de dados, a base de conhecimento, o cliente \
                    de IA, os projetos cadastrados, as conexões e se o comando cba está no \
                    terminal.",
        retorno: "versao, diretorioDados, base, baseSugerida, cliente, primeiroUsoConcluido, \
                  projetos [{id, nome}], conexoes (quantidade) e comandoNoTerminal",
        argumentos: &[],
        opcoes: &[],
        destrutiva: false,
        simulavel: false,
        credencial: Credencial::Nenhuma,
        executar: situacao,
    }],
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SituacaoApp {
    versao: &'static str,
    diretorio_dados: PathBuf,
    #[serde(flatten)]
    situacao: Situacao,
    conexoes: usize,
    comando_no_terminal: SituacaoComando,
}

fn situacao(ctx: &Contexto, _: &Entrada) -> Resultado {
    let s = primeiro_uso::situacao(&ctx.dados).map_err(ErroAdmin::falha_externa)?;
    let conexoes = crate::conexoes::conexoes(&ctx.dados)
        .map_err(ErroAdmin::falha_externa)?
        .len();
    let comando = comando_terminal::situacao();
    let mut texto = format!(
        "{} {}\nDiretório de dados: {}\n",
        cba_core::PRODUTO,
        cba_core::VERSAO,
        ctx.dados.raiz().display()
    );
    texto.push_str(&match &s.base {
        Some(b) => format!("Base de conhecimento: {}\n", b.display()),
        None => "Base de conhecimento: não escolhida\n".into(),
    });
    texto.push_str(&format!(
        "Cliente de IA: {}\n",
        match s.cliente {
            Some(ClientePreferido::TerminalEmbutido) => "Claude Code no terminal do app",
            Some(ClientePreferido::ClaudeDesktop) => "Claude Desktop",
            None => "não escolhido",
        }
    ));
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
    texto.push_str(&format!("Comando cba no terminal: {}", comando.resumo()));
    Ok(Saida::nova(
        SituacaoApp {
            versao: cba_core::VERSAO,
            diretorio_dados: ctx.dados.raiz().to_path_buf(),
            situacao: s,
            conexoes,
            comando_no_terminal: comando,
        },
        texto,
    ))
}
