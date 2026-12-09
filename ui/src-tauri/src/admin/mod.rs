//! `cba admin <grupo> <ação> [opções]`: a administração do app pela linha de
//! comando (épico #492, fundação na #493). Guia para agentes: `docs/cli.md`.
//!
//! O CLI chama as mesmas funções que os comandos Tauri chamam (a regra de
//! negócio não é duplicada) e não toca no Tauri: funciona com o app aberto ou
//! fechado. Pensado para agentes de IA:
//!
//! - nunca pergunta nada; ação destrutiva sem `--confirmar` sai com código 1 e
//!   explica o que faria, e `--simular` mostra a prévia onde a UI tem uma;
//! - saída legível por padrão e `--json` com o contrato estável de [`saida`];
//! - códigos de saída documentados, nunca 2 ([`saida::Codigo`]);
//! - `cba admin esquema --json` descreve tudo ([`ajuda::esquema`]);
//! - segredos só por `--credencial-stdin` ou `--credencial-env` ([`credencial`]).
//!
//! As gravações de configuração passam pela trava e avisam as telas abertas
//! ([`cba_core::configuracao`]). Nas sessões de análise, o receptor de hooks
//! nega o `cba admin` ([`cba_session::protecao::executa_cba_admin`]).
//!
//! # Como acrescentar um grupo
//!
//! Um arquivo `admin/<grupo>.rs` com `pub const GRUPO: Grupo`, cujas ações
//! chamam as funções comuns dos módulos do app, e uma linha em [`GRUPOS`]. A
//! ajuda e o esquema saem do registro sozinhos; o guia `docs/cli.md` ganha a
//! seção do grupo.

mod acesso;
mod ajuda;
mod app;
mod base;
mod clones;
mod conexao;
mod projeto;
mod textos;
// Parte da API (valores repetidos, confirmação, credencial, códigos) só é usada
// pelos grupos das #494 a #497; os testes daqui a exercitam.
#[allow(dead_code)]
pub mod credencial;
#[allow(dead_code)]
pub mod registro;
#[allow(dead_code)]
pub mod saida;

use std::io::{self, Write};

use cba_core::dados::DiretorioDados;
use serde_json::json;

pub use app::texto_da_situacao;
#[allow(unused_imports)]
pub use registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo, Opcao};
#[allow(unused_imports)]
pub use saida::{Codigo, ErroAdmin, Resultado, Saida};

/// Grupos do `cba admin`, na ordem da ajuda. Cada sub-issue do épico #492
/// acrescenta o seu.
pub const GRUPOS: &[Grupo] = &[
    app::GRUPO,
    base::GRUPO,
    clones::GRUPO,
    textos::GRUPO,
    conexao::GRUPO,
    projeto::GRUPO,
    acesso::GRUPO,
];

/// O que os argumentos pedem.
#[derive(Debug)]
enum Pedido<'a> {
    Ajuda(String),
    Esquema,
    Executar(&'a Grupo, &'a Acao, Entrada),
}

/// Lê os argumentos (depois de `admin`). Devolve se a saída é JSON e o pedido.
fn interpretar<'a>(grupos: &'a [Grupo], args: &[String]) -> (bool, Result<Pedido<'a>, ErroAdmin>) {
    let json = args.iter().any(|a| a == "--json");
    let ajuda = args.iter().any(|a| a == "--help" || a == "-h");
    let resto: Vec<String> = args
        .iter()
        .filter(|a| !matches!(a.as_str(), "--json" | "--help" | "-h"))
        .cloned()
        .collect();
    (json, pedido(grupos, &resto, ajuda, json))
}

fn pedido<'a>(
    grupos: &'a [Grupo],
    resto: &[String],
    ajuda: bool,
    json: bool,
) -> Result<Pedido<'a>, ErroAdmin> {
    let Some(nome_grupo) = resto.first() else {
        return Ok(Pedido::Ajuda(ajuda::geral(grupos)));
    };
    if nome_grupo == "esquema" {
        if let Some(a) = resto.get(1) {
            return Err(ErroAdmin::uso(format!(
                "argumento a mais: {a}. Veja: cba admin esquema --help"
            )));
        }
        if ajuda {
            return Ok(Pedido::Ajuda(
                "cba admin esquema [--json]\n\nDescreve os grupos, as ações, as opções e os \
                 códigos de saída. Com --json, o esquema vem em \"dados\"."
                    .into(),
            ));
        }
        return Ok(Pedido::Esquema);
    }
    let Some(grupo) = grupos.iter().find(|g| g.nome == nome_grupo.as_str()) else {
        return Err(ErroAdmin::uso(format!(
            "grupo desconhecido: {nome_grupo}. Grupos: {}, esquema. Veja: cba admin --help",
            grupos.iter().map(|g| g.nome).collect::<Vec<_>>().join(", ")
        )));
    };
    let Some(nome_acao) = resto.get(1) else {
        return Ok(Pedido::Ajuda(ajuda::do_grupo(grupo)));
    };
    let Some(acao) = grupo.acoes.iter().find(|a| a.nome == nome_acao.as_str()) else {
        return Err(ErroAdmin::uso(format!(
            "ação desconhecida em {}: {nome_acao}. Ações: {}. Veja: cba admin {} --help",
            grupo.nome,
            grupo
                .acoes
                .iter()
                .map(|a| a.nome)
                .collect::<Vec<_>>()
                .join(", "),
            grupo.nome
        )));
    };
    if ajuda {
        return Ok(Pedido::Ajuda(ajuda::da_acao(grupo, acao)));
    }
    let prefixo = format!("cba admin {} {}", grupo.nome, acao.nome);
    let mut entrada = registro::ler_entrada(acao, &resto[2..], &prefixo)?;
    entrada.json = json;
    Ok(Pedido::Executar(grupo, acao, entrada))
}

/// Executa o pedido. O diretório de dados só é aberto para executar uma ação.
fn executar(
    pedido: Pedido<'_>,
    grupos: &[Grupo],
    dados: impl FnOnce() -> io::Result<DiretorioDados>,
) -> Resultado {
    match pedido {
        Pedido::Ajuda(texto) => Ok(Saida::nova(json!({ "ajuda": texto }), texto)),
        Pedido::Esquema => {
            let e = ajuda::esquema(grupos);
            let texto = serde_json::to_string_pretty(&e).unwrap_or_default();
            Ok(Saida::nova(e, texto))
        }
        Pedido::Executar(grupo, acao, entrada) => {
            let dados = dados().map_err(|e| {
                ErroAdmin::falha_externa(format!("diretório de dados do app inacessível: {e}"))
            })?;
            let inicio = std::time::Instant::now();
            let r = (acao.executar)(&Contexto { dados }, &entrada);
            // Só o comando e o desfecho: nem argumentos, nem resultado.
            tracing::info!(
                grupo = grupo.nome,
                acao = acao.nome,
                duracao_ms = inicio.elapsed().as_millis() as u64,
                desfecho = r.as_ref().err().map_or("ok", |e| e.codigo.nome()),
                "cba admin"
            );
            r
        }
    }
}

/// Roda `cba admin` com os argumentos dados (os que vêm depois de `admin`) e
/// devolve o código de saída.
pub fn rodar(args: &[String]) -> i32 {
    if let Ok(dados) = DiretorioDados::padrao() {
        let _ = cba_core::log::iniciar(&dados.logs(), "admin");
    }
    rodar_com(
        GRUPOS,
        args,
        DiretorioDados::padrao,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )
}

fn rodar_com(
    grupos: &[Grupo],
    args: &[String],
    dados: impl FnOnce() -> io::Result<DiretorioDados>,
    saida: &mut impl Write,
    erros: &mut impl Write,
) -> i32 {
    let (json, pedido) = interpretar(grupos, args);
    let resultado = pedido.and_then(|p| executar(p, grupos, dados));
    saida::escrever(&resultado, json, saida, erros)
}

#[cfg(test)]
mod app_base_tests;
#[cfg(test)]
mod tests;
