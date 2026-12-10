//! Grupo `textos` do `cba admin` (#496): os textos editáveis da base
//! (templates, roteiros, prompts prontos, a exportação em HTML e as regras de
//! cada projeto), como Configurações › Textos. Chama as funções de
//! [`crate::configuracoes`], as mesmas da tela. Um texto é identificado pelo
//! `arquivo`, o caminho relativo à base que `listar` mostra.

use super::registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo};
use super::saida::{ErroAdmin, Resultado, Saida};
use crate::configuracoes::{self, EstadoTexto, GrupoTexto, LeituraTexto};
use cba_core::dados::DiretorioDados;

const ARQUIVO: Argumento = Argumento {
    nome: "arquivo",
    descricao: "o texto, pelo caminho relativo à base (veja cba admin textos listar)",
    obrigatorio: true,
};

pub const GRUPO: Grupo = Grupo {
    nome: "textos",
    descricao: "textos editáveis da base: templates, roteiros, prompts e regras dos projetos",
    acoes: &[
        Acao {
            nome: "listar",
            descricao: "Lista os textos editáveis e a situação de cada um na base: o padrão do \
                        app, uma cópia igual ao padrão, editado ou ilegível.",
            retorno: "lista de {grupo, id, rotulo, arquivo, estado (padrao, igualAoPadrao, \
                      editado, ilegivel)}",
            argumentos: &[],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: listar,
        },
        Acao {
            nome: "exportar",
            descricao: "Escreve o texto que vale hoje (a cópia da base ou, sem ela, o padrão). \
                        Em texto, só o conteúdo, para redirecionar a um arquivo.",
            retorno: "grupo, id, rotulo, arquivo, texto, padrao, estado, variaveis [{nome, \
                      descricao}] e versao",
            argumentos: &[ARQUIVO],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: exportar,
        },
        Acao {
            nome: "restaurar",
            descricao: "Volta ao texto padrão: apaga a cópia da base (vale o padrão do app). Nas \
                        regras de um projeto, grava o padrão por cima.",
            retorno: "o texto restaurado, como em exportar",
            argumentos: &[ARQUIVO],
            opcoes: &[],
            destrutiva: true,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: restaurar,
        },
    ],
};

fn listar(ctx: &Contexto, _: &Entrada) -> Resultado {
    listar_textos(&ctx.dados)
}

fn exportar(ctx: &Contexto, e: &Entrada) -> Resultado {
    exportar_texto(&ctx.dados, e.argumento("arquivo").unwrap_or_default())
}

fn restaurar(ctx: &Contexto, e: &Entrada) -> Resultado {
    restaurar_texto(&ctx.dados, e)
}

/// Erro de uma função comum (texto), no código certo.
fn da_funcao(msg: String) -> ErroAdmin {
    if msg.contains("não é um texto editável") {
        ErroAdmin::nao_encontrado(format!("{msg}. Veja: cba admin textos listar"))
    } else if msg.contains("ainda não foi escolhida") {
        ErroAdmin::validacao(format!("{msg}. Use: cba admin base configurar <pasta>"))
    } else {
        ErroAdmin::falha_externa(msg)
    }
}

fn nome_do_estado(e: EstadoTexto) -> &'static str {
    match e {
        EstadoTexto::Padrao => "padrão",
        EstadoTexto::IgualAoPadrao => "cópia igual ao padrão",
        EstadoTexto::Editado => "editado",
        EstadoTexto::Ilegivel => "ilegível (vale o padrão)",
    }
}

fn nome_do_grupo(g: GrupoTexto) -> &'static str {
    match g {
        GrupoTexto::Template => "Templates",
        GrupoTexto::Roteiro => "Roteiros",
        GrupoTexto::Prompt => "Prompts prontos",
        GrupoTexto::Exportacao => "Exportação em HTML",
        GrupoTexto::RegrasDoProjeto => "Regras dos projetos",
    }
}

pub(super) fn listar_textos(dados: &DiretorioDados) -> Resultado {
    let lista = configuracoes::textos(dados).map_err(da_funcao)?;
    let mut texto = String::new();
    let mut grupo = None;
    for t in &lista {
        if grupo != Some(t.grupo) {
            grupo = Some(t.grupo);
            texto.push_str(&format!("{}:\n", nome_do_grupo(t.grupo)));
        }
        texto.push_str(&format!(
            "  {} — {} ({})\n",
            t.arquivo,
            t.rotulo,
            nome_do_estado(t.estado)
        ));
    }
    Ok(Saida::nova(&lista, texto))
}

pub(super) fn exportar_texto(dados: &DiretorioDados, arquivo: &str) -> Resultado {
    let leitura: LeituraTexto =
        configuracoes::ler_texto(dados, arquivo.trim()).map_err(da_funcao)?;
    let texto = leitura.texto.clone();
    let mut saida = Saida::nova(&leitura, texto);
    if leitura.estado == EstadoTexto::Ilegivel {
        saida = saida.com_aviso(format!(
            "a cópia de {} na base está ilegível; saiu o texto padrão",
            leitura.arquivo
        ));
    }
    Ok(saida)
}

pub(super) fn restaurar_texto(dados: &DiretorioDados, e: &Entrada) -> Resultado {
    let arquivo = e.argumento("arquivo").unwrap_or_default().trim();
    let atual = configuracoes::ler_texto(dados, arquivo).map_err(da_funcao)?;
    if atual.estado == EstadoTexto::Padrao {
        return Ok(Saida::nova(
            &atual,
            format!("{arquivo} já é o texto padrão: nada a restaurar."),
        ));
    }
    let o_que_faria = if atual.grupo == GrupoTexto::RegrasDoProjeto {
        format!(
            "Gravaria o texto padrão por cima de {arquivo} ({}); o texto atual se perde",
            nome_do_estado(atual.estado)
        )
    } else {
        format!(
            "Apagaria a cópia de {arquivo} na base ({}); volta a valer o texto padrão do app",
            nome_do_estado(atual.estado)
        )
    };
    e.exigir_confirmacao(&o_que_faria)?;
    let feito = configuracoes::restaurar_texto(dados, arquivo).map_err(da_funcao)?;
    Ok(Saida::nova(
        &feito,
        format!("{arquivo} voltou ao texto padrão."),
    ))
}
