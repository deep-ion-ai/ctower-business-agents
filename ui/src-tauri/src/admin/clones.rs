//! Grupo `clones` do `cba admin` (#496): a pasta base dos clones dos
//! repositórios de código, como Configurações › Repositórios. Chama as funções
//! de [`crate::clones`], as mesmas da tela.

use std::path::PathBuf;

use serde::Serialize;

use super::registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo};
use super::saida::{ErroAdmin, Resultado, Saida};
use crate::clones;
use crate::primeiro_uso::Preferencias;

pub const GRUPO: Grupo = Grupo {
    nome: "clones",
    descricao: "pasta base dos clones dos repositórios de código",
    acoes: &[Acao {
        nome: "pasta",
        descricao: "Sem argumento, mostra a pasta base dos clones (a escolhida ou a sugerida, \
                    Documentos/ctower-business-repos). Com <pasta>, grava a escolhida.",
        retorno: "pasta (a que vale; null se não há sugestão), escolhida (true se gravada nas \
                  preferências) e sugerida",
        argumentos: &[Argumento {
            nome: "pasta",
            descricao: "caminho completo da pasta base dos clones",
            obrigatorio: false,
        }],
        opcoes: &[],
        destrutiva: false,
        simulavel: false,
        credencial: Credencial::Nenhuma,
        executar: pasta,
    }],
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PastaClones {
    pasta: Option<PathBuf>,
    escolhida: bool,
    sugerida: Option<PathBuf>,
}

fn pasta(ctx: &Contexto, e: &Entrada) -> Resultado {
    pasta_dos_clones(&ctx.dados, e.argumento("pasta"))
}

pub(super) fn pasta_dos_clones(
    dados: &cba_core::dados::DiretorioDados,
    nova: Option<&str>,
) -> Resultado {
    let gravada = match nova {
        Some(p) => Some(clones::definir_pasta_clones(dados, p).map_err(|m| {
            if m.contains("caminho completo") {
                ErroAdmin::validacao(m)
            } else {
                ErroAdmin::falha_externa(m)
            }
        })?),
        None => None,
    };
    let escolhida = Preferencias::ler(dados)
        .map_err(ErroAdmin::falha_externa)?
        .pasta_clones
        .is_some();
    let atual = clones::pasta_clones(dados).map_err(ErroAdmin::falha_externa)?;
    let texto = match (&gravada, &atual) {
        (Some(p), _) => format!("Pasta base dos clones: {}.", p.display()),
        (None, Some(p)) if escolhida => format!("Pasta base dos clones: {}", p.display()),
        (None, Some(p)) => format!("Pasta base dos clones: {} (a sugerida)", p.display()),
        (None, None) => "Pasta base dos clones: não escolhida, e não há sugestão neste sistema. \
                         Use: cba admin clones pasta <pasta>"
            .into(),
    };
    Ok(Saida::nova(
        PastaClones {
            pasta: atual,
            escolhida,
            sugerida: clones::pasta_clones_sugerida(),
        },
        texto,
    ))
}
